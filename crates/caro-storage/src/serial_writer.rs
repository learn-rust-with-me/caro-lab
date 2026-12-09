//! One-flight command/acknowledgment transport for a dedicated storage writer.
//!
//! This is a foundation, not a durable queue. Admission is not a write ACK.
//! The caller must validate payload size, use immutable command types, retain
//! failed/ambiguous commands, and hold the project lock until the worker joins.
use std::io;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

/// Transport identity, unique within a single writer lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestId(u64);

impl RequestId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerFault {
    Disconnected,
    UnexpectedAck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionError {
    Full,
    Closed,
    Fault(WorkerFault),
    IdExhausted,
}

/// Admission failed without transferring ownership of the original payload.
pub struct Rejected<C> {
    pub reason: AdmissionError,
    pub command: Arc<C>,
}

// Do not include the command in diagnostics.
impl<C> std::fmt::Debug for Rejected<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rejected")
            .field("reason", &self.reason)
            .finish_non_exhaustive()
    }
}

/// A matching acknowledgment, including the exact original command on error.
pub struct Completion<C, R> {
    pub id: RequestId,
    pub command: Arc<C>,
    pub result: io::Result<R>,
}

pub enum WriterPoll<C, R> {
    Idle,
    Pending,
    Completed(Completion<C, R>),
    Failed(WorkerFault),
}

struct Request<C> {
    id: RequestId,
    command: Arc<C>,
}

struct Ack<R> {
    id: RequestId,
    result: io::Result<R>,
}

/// Sole producer/ACK consumer. No clone, blocking receive, send, or join API.
/// An outstanding request survives channel failure until the client is dropped.
pub struct WriterClient<C, R> {
    commands: Option<SyncSender<Request<C>>>,
    acks: Receiver<Ack<R>>,
    pending: Option<Request<C>>,
    last_id: u64,
    fault: Option<WorkerFault>,
}

impl<C, R> WriterClient<C, R> {
    pub fn pending(&self) -> Option<(RequestId, &Arc<C>)> {
        self.pending.as_ref().map(|r| (r.id, &r.command))
    }

    /// Stop accepting commands without cancelling the current write or ACK.
    pub fn close_admission(&mut self) {
        drop(self.commands.take());
    }

    fn set_fault(&mut self, fault: WorkerFault) {
        self.fault = Some(fault);
        self.close_admission();
    }

    pub fn try_submit(&mut self, command: Arc<C>) -> Result<RequestId, Rejected<C>> {
        let reject = |reason, command| Err(Rejected { reason, command });
        if let Some(fault) = self.fault {
            return reject(AdmissionError::Fault(fault), command);
        }
        let Some(sender) = &self.commands else {
            return reject(AdmissionError::Closed, command);
        };
        if self.pending.is_some() {
            return reject(AdmissionError::Full, command);
        }
        let Some(next) = self.last_id.checked_add(1) else {
            return reject(AdmissionError::IdExhausted, command);
        };
        let id = RequestId(next);
        match sender.try_send(Request {
            id,
            command: Arc::clone(&command),
        }) {
            Ok(()) => {
                self.last_id = next;
                self.pending = Some(Request { id, command });
                Ok(id)
            }
            Err(TrySendError::Full(_)) => reject(AdmissionError::Full, command),
            Err(TrySendError::Disconnected(_)) => {
                self.set_fault(WorkerFault::Disconnected);
                reject(AdmissionError::Fault(WorkerFault::Disconnected), command)
            }
        }
    }

    fn accept_ack(&mut self, ack: Ack<R>) -> WriterPoll<C, R> {
        match self.pending.take() {
            Some(request) if request.id == ack.id => WriterPoll::Completed(Completion {
                id: request.id,
                command: request.command,
                result: ack.result,
            }),
            request => {
                self.pending = request;
                self.set_fault(WorkerFault::UnexpectedAck);
                WriterPoll::Failed(WorkerFault::UnexpectedAck)
            }
        }
    }

    /// Poll without waiting. On failure, pending() retains the unknown outcome.
    pub fn poll(&mut self) -> WriterPoll<C, R> {
        if let Some(fault) = self.fault {
            return WriterPoll::Failed(fault);
        }
        match self.acks.try_recv() {
            Ok(ack) => self.accept_ack(ack),
            Err(TryRecvError::Empty) if self.pending.is_some() => WriterPoll::Pending,
            Err(TryRecvError::Empty) => WriterPoll::Idle,
            Err(TryRecvError::Disconnected) => {
                if self.pending.is_none() && self.commands.is_none() {
                    return WriterPoll::Idle;
                }
                self.set_fault(WorkerFault::Disconnected);
                WriterPoll::Failed(WorkerFault::Disconnected)
            }
        }
    }
}

/// Keep this owner outside Iced state. Close admission (or drop the client),
/// drain the matching ACK, then join before releasing the project lock.
/// Dropping a JoinHandle detaches; this type deliberately does not join in Drop.
#[must_use = "close admission and join the writer before releasing the project lock"]
pub struct WriterThread {
    handle: JoinHandle<()>,
}

impl WriterThread {
    pub fn is_finished(&self) -> bool {
        self.handle.is_finished()
    }

    pub fn join(self) -> thread::Result<()> {
        self.handle.join()
    }
}

/// Start one serial writer, with bounded mailboxes of one command and one ACK.
/// The handler runs only on the dedicated thread and must return success only
/// when its storage contract has succeeded. A panic is an unknown outcome.
pub fn spawn_serial_writer<C, R, H>(
    mut handler: H,
) -> io::Result<(WriterClient<C, R>, WriterThread)>
where
    C: Send + Sync + 'static,
    R: Send + 'static,
    H: FnMut(&C) -> io::Result<R> + Send + 'static,
{
    let (commands, incoming) = mpsc::sync_channel::<Request<C>>(1);
    let (outgoing, acks) = mpsc::sync_channel(1);
    let handle = thread::Builder::new()
        .name("caro-persistence-writer".into())
        .spawn(move || {
            while let Ok(request) = incoming.recv() {
                let result = handler(request.command.as_ref());
                // One-flight admission guarantees space for the matching ACK.
                // If the client disappeared or the invariant fails, stop.
                if outgoing
                    .try_send(Ack {
                        id: request.id,
                        result,
                    })
                    .is_err()
                {
                    break;
                }
            }
        })?;
    Ok((
        WriterClient {
            commands: Some(commands),
            acks,
            pending: None,
            last_id: 0,
            fault: None,
        },
        WriterThread { handle },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const WAIT: Duration = Duration::from_secs(10);

    struct Harness {
        client: WriterClient<u32, u32>,
        commands: Receiver<Request<u32>>,
        acks: SyncSender<Ack<u32>>,
    }

    fn harness() -> Harness {
        let (commands, incoming) = mpsc::sync_channel(1);
        let (outgoing, acks) = mpsc::sync_channel(1);
        Harness {
            client: WriterClient {
                commands: Some(commands),
                acks,
                pending: None,
                last_id: 0,
                fault: None,
            },
            commands: incoming,
            acks: outgoing,
        }
    }

    #[test]
    fn outstanding_blocks_admission_even_with_ack_waiting() {
        let mut h = harness();
        let first = Arc::new(1);
        let id = h.client.try_submit(Arc::clone(&first)).unwrap();
        let request = h.commands.recv_timeout(WAIT).unwrap();
        assert_eq!(request.id, id);
        assert!(matches!(h.client.poll(), WriterPoll::Pending));
        assert!(h.acks.try_send(Ack { id, result: Ok(10) }).is_ok());
        let next = Arc::new(2);
        let rejected = h.client.try_submit(Arc::clone(&next)).unwrap_err();
        assert_eq!(rejected.reason, AdmissionError::Full);
        assert!(Arc::ptr_eq(&rejected.command, &next));
        let WriterPoll::Completed(done) = h.client.poll() else {
            panic!("expected matching ACK");
        };
        assert_eq!(done.id, id);
        assert!(Arc::ptr_eq(&done.command, &first));
        assert_eq!(done.result.unwrap(), 10);
        assert!(matches!(h.client.poll(), WriterPoll::Idle));
        assert_eq!(h.client.try_submit(next).unwrap().get(), id.get() + 1);
    }

    #[test]
    fn full_mailbox_returns_exact_payload_without_consuming_id() {
        let mut h = harness();
        assert!(h
            .client
            .commands
            .as_ref()
            .unwrap()
            .try_send(Request {
                id: RequestId(99),
                command: Arc::new(9),
            })
            .is_ok());
        let original = Arc::new(1);
        let rejected = h.client.try_submit(Arc::clone(&original)).unwrap_err();
        assert_eq!(rejected.reason, AdmissionError::Full);
        assert!(Arc::ptr_eq(&original, &rejected.command));
        assert!(h.client.pending().is_none());
        assert_eq!(h.client.last_id, 0);
        h.commands.recv_timeout(WAIT).unwrap();
        assert_eq!(h.client.try_submit(original).unwrap().get(), 1);
    }

    #[test]
    fn disconnected_admission_retains_original_payload() {
        let mut h = harness();
        drop(h.commands);
        let original = Arc::new(7);
        let rejected = h.client.try_submit(Arc::clone(&original)).unwrap_err();
        assert_eq!(
            rejected.reason,
            AdmissionError::Fault(WorkerFault::Disconnected)
        );
        assert!(Arc::ptr_eq(&original, &rejected.command));
        assert!(h.client.pending().is_none());
        assert!(matches!(
            h.client.poll(),
            WriterPoll::Failed(WorkerFault::Disconnected)
        ));
    }

    #[test]
    fn wrong_ack_fails_closed_without_releasing_request() {
        let mut h = harness();
        let original = Arc::new(7);
        let id = h.client.try_submit(Arc::clone(&original)).unwrap();
        assert!(h
            .acks
            .try_send(Ack {
                id: RequestId(id.get() + 1),
                result: Ok(1),
            })
            .is_ok());
        assert!(matches!(
            h.client.poll(),
            WriterPoll::Failed(WorkerFault::UnexpectedAck)
        ));
        let (retained_id, retained) = h.client.pending().unwrap();
        assert_eq!(retained_id, id);
        assert!(Arc::ptr_eq(&original, retained));
        assert_eq!(
            h.client.try_submit(Arc::new(8)).unwrap_err().reason,
            AdmissionError::Fault(WorkerFault::UnexpectedAck)
        );
    }

    #[test]
    fn duplicate_ack_cannot_release_next_request() {
        let mut h = harness();
        let first = h.client.try_submit(Arc::new(1)).unwrap();
        h.commands.recv_timeout(WAIT).unwrap();
        assert!(h
            .acks
            .try_send(Ack {
                id: first,
                result: Ok(1),
            })
            .is_ok());
        assert!(matches!(h.client.poll(), WriterPoll::Completed(_)));
        let second = h.client.try_submit(Arc::new(2)).unwrap();
        assert!(h
            .acks
            .try_send(Ack {
                id: first,
                result: Ok(1),
            })
            .is_ok());
        assert!(matches!(
            h.client.poll(),
            WriterPoll::Failed(WorkerFault::UnexpectedAck)
        ));
        assert_eq!(h.client.pending().unwrap().0, second);
    }

    #[test]
    fn id_exhaustion_does_not_wrap() {
        let mut h = harness();
        h.client.last_id = u64::MAX;
        let original = Arc::new(7);
        let rejected = h.client.try_submit(Arc::clone(&original)).unwrap_err();
        assert_eq!(rejected.reason, AdmissionError::IdExhausted);
        assert!(Arc::ptr_eq(&original, &rejected.command));
        assert!(h.client.pending().is_none());
        assert!(matches!(h.commands.try_recv(), Err(TryRecvError::Empty)));
    }

    #[test]
    fn real_worker_serializes_and_closes_without_discarding_ack() {
        let (started_tx, started) = mpsc::sync_channel(1);
        let (release, released) = mpsc::sync_channel(1);
        let mut calls = 0;
        let (mut client, worker) = spawn_serial_writer(move |command: &u32| {
            calls += 1;
            started_tx.try_send(*command).map_err(io::Error::other)?;
            released.recv_timeout(WAIT).map_err(io::Error::other)?;
            Ok(calls)
        })
        .unwrap();
        let first = client.try_submit(Arc::new(10)).unwrap();
        assert_eq!(started.recv_timeout(WAIT).unwrap(), 10);
        assert!(matches!(client.poll(), WriterPoll::Pending));
        assert_eq!(
            client.try_submit(Arc::new(20)).unwrap_err().reason,
            AdmissionError::Full
        );
        release.try_send(()).unwrap();
        let ack = client.acks.recv_timeout(WAIT).unwrap();
        let WriterPoll::Completed(done) = client.accept_ack(ack) else {
            panic!("expected first ACK");
        };
        assert_eq!(done.id, first);
        assert_eq!(done.result.unwrap(), 1);
        let second = client.try_submit(Arc::new(20)).unwrap();
        assert_eq!(started.recv_timeout(WAIT).unwrap(), 20);
        client.close_admission();
        assert_eq!(
            client.try_submit(Arc::new(30)).unwrap_err().reason,
            AdmissionError::Closed
        );
        release.try_send(()).unwrap();
        worker.join().unwrap();
        let WriterPoll::Completed(done) = client.poll() else {
            panic!("expected final ACK");
        };
        assert_eq!(done.id, second);
        assert_eq!(done.result.unwrap(), 2);
        assert!(matches!(client.poll(), WriterPoll::Idle));
    }

    #[test]
    fn write_error_ack_returns_original_payload() {
        let (mut client, worker) = spawn_serial_writer(|_: &u32| -> io::Result<()> {
            Err(io::Error::other("injected failure"))
        })
        .unwrap();
        let original = Arc::new(7);
        let id = client.try_submit(Arc::clone(&original)).unwrap();
        client.close_admission();
        worker.join().unwrap();
        let WriterPoll::Completed(done) = client.poll() else {
            panic!("expected error ACK");
        };
        assert_eq!(done.id, id);
        assert!(done.result.is_err());
        assert!(Arc::ptr_eq(&original, &done.command));
    }

    #[test]
    fn panicking_worker_retains_ambiguous_request() {
        let (mut client, worker) = spawn_serial_writer(|_: &u32| -> io::Result<()> {
            panic!("injected panic");
        })
        .unwrap();
        let original = Arc::new(7);
        let id = client.try_submit(Arc::clone(&original)).unwrap();
        client.close_admission();
        assert!(worker.join().is_err());
        assert!(matches!(
            client.poll(),
            WriterPoll::Failed(WorkerFault::Disconnected)
        ));
        let (retained_id, retained) = client.pending().unwrap();
        assert_eq!(retained_id, id);
        assert!(Arc::ptr_eq(&original, retained));
        assert_eq!(
            client.try_submit(Arc::new(8)).unwrap_err().reason,
            AdmissionError::Fault(WorkerFault::Disconnected)
        );
    }

    #[test]
    fn dropping_idle_client_allows_explicit_join() {
        let (client, worker) = spawn_serial_writer(|_: &u32| Ok(())).unwrap();
        drop(client);
        worker.join().unwrap();
    }
}

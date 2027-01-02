use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

pub struct Workshop<T> {
    make: Arc<dyn Fn(usize) -> T + Send + Sync>,
    bench: Option<(usize, Receiver<T>)>,
}

impl<T: Send + 'static> Workshop<T> {
    pub fn new(make: impl Fn(usize) -> T + Send + Sync + 'static) -> Workshop<T> {
        Workshop { make: Arc::new(make), bench: None }
    }

    pub fn make(&self, wanted: usize) -> T {
        (self.make)(wanted)
    }

    pub fn ask(&mut self, wanted: usize) {
        if self.bench.is_some() {
            return;
        }
        let (send, receive) = channel();
        let make = self.make.clone();
        crate::host::thread::spawn(move || {
            let _ = send.send(make(wanted));
        });
        self.bench = Some((wanted, receive));
    }

    pub fn take(&mut self) -> Option<(usize, Option<T>)> {
        let (wanted, receive) = self.bench.as_ref()?;
        let made = match receive.try_recv() {
            Ok(made) => (*wanted, Some(made)),
            Err(TryRecvError::Disconnected) => (*wanted, None),
            Err(TryRecvError::Empty) => return None,
        };
        self.bench = None;
        Some(made)
    }
}

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;

/// Who is told what happens. Once somebody has been taken off the list, they are not called any
/// more, not even by a thread that had already begun to tell everybody.
pub(crate) struct Listeners<F> {
    state: Mutex<State<F>>,
    done: Condvar,
}

struct State<F> {
    next: u64,
    all: Vec<(u64, F)>,
    /// Who is being called right now, and by which thread.
    running: Vec<(ThreadId, u64)>,
}

impl<F: Copy> Listeners<F> {
    pub(crate) fn new() -> Self {
        Self {
            state: Mutex::new(State {
                next: 1,
                all: Vec::new(),
                running: Vec::new(),
            }),
            done: Condvar::new(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State<F>> {
        // Nothing in here can panic half way through a change.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The number that takes the listener off the list again.
    pub(crate) fn add(&self, listener: F) -> u64 {
        let mut state = self.state();
        let number = state.next;
        state.next += 1;
        state.all.push((number, listener));
        number
    }

    /// Takes one off the list, and waits for a call to it that is still running. A listener that
    /// does this does not wait: it could be waiting for itself.
    pub(crate) fn remove(&self, number: u64) -> bool {
        let mut state = self.state();
        let before = state.all.len();
        state.all.retain(|(other, _)| *other != number);
        let found = state.all.len() < before;
        self.wait(state, |running| running == number);
        found
    }

    /// Takes all off the list, as [`remove`](Self::remove) does.
    pub(crate) fn clear(&self) {
        let mut state = self.state();
        state.all.clear();
        self.wait(state, |_| true);
    }

    fn wait(&self, mut state: MutexGuard<'_, State<F>>, whom: impl Fn(u64) -> bool) {
        let me = std::thread::current().id();
        if state.running.iter().any(|(thread, _)| *thread == me) {
            return;
        }
        while state.running.iter().any(|(_, number)| whom(*number)) {
            state = self
                .done
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Calls everybody who is on the list now, one after the other.
    pub(crate) fn tell(&self, call: impl Fn(F)) {
        let numbers: Vec<u64> = self.state().all.iter().map(|(number, _)| *number).collect();
        for number in numbers {
            let me = (std::thread::current().id(), number);
            let mut state = self.state();
            let found = state.all.iter().find(|(other, _)| *other == number);
            let Some((_, listener)) = found.copied() else {
                continue;
            };
            state.running.push(me);
            drop(state);
            let _running = Running(self, me);
            call(listener);
        }
    }
}

/// Ends a call, even one that panics.
struct Running<'a, F: Copy>(&'a Listeners<F>, (ThreadId, u64));

impl<F: Copy> Drop for Running<'_, F> {
    fn drop(&mut self) {
        let mut state = self.0.state();
        if let Some(at) = state.running.iter().rposition(|run| *run == self.1) {
            state.running.remove(at);
        }
        self.0.done.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use super::*;

    #[test]
    fn everybody_on_the_list_is_told() {
        let list = Listeners::new();
        let (one, two) = (list.add(1), list.add(2));
        let told = Mutex::new(Vec::new());
        list.tell(|who| told.lock().unwrap().push(who));
        assert!(list.remove(one));
        assert!(!list.remove(one));
        list.tell(|who| told.lock().unwrap().push(who));
        assert_eq!(*told.lock().unwrap(), [1, 2, 2]);
        assert_ne!(list.add(3), two);
        list.clear();
        list.tell(|_| panic!("nobody is there"));
    }

    #[test]
    fn nobody_is_called_after_leaving() {
        let list = Listeners::new();
        let number = list.add(());
        let (inside, calls) = (mpsc::channel(), AtomicU32::new(0));
        thread::scope(|scope| {
            scope.spawn(|| {
                list.tell(|()| {
                    inside.0.send(()).unwrap();
                    thread::sleep(Duration::from_millis(60));
                    calls.fetch_add(1, Ordering::SeqCst);
                });
            });
            inside.1.recv().unwrap();
            list.remove(number);
            // The call that was running is over by now.
            assert_eq!(calls.load(Ordering::SeqCst), 1);
        });
    }

    #[test]
    fn a_listener_may_leave_while_it_is_called() {
        let list = Listeners::new();
        let (one, two) = (list.add(1), list.add(2));
        let told = Mutex::new(Vec::new());
        list.tell(|who| {
            told.lock().unwrap().push(who);
            list.remove(one);
            list.remove(two);
        });
        assert_eq!(*told.lock().unwrap(), [1]);
        list.add(5);
        list.tell(|_| list.clear());
    }

    #[test]
    fn a_call_that_panics_ends_too() {
        let list = Listeners::new();
        let number = list.add(());
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            list.tell(|()| panic!("on purpose"));
        }));
        assert!(done.is_err());
        // Would wait forever otherwise.
        assert!(list.remove(number));
    }
}

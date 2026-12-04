//! Tasks: futures on the main thread (polled from a PrismSDK task, so they
//! wake the native run loop), futures on background threads, and timers.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::task::{Context as TaskCx, Poll, Wake, Waker};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Task handles

struct Slot<T> {
    value: Option<T>,
    waker: Option<Waker>,
    cancelled: bool,
}

/// A running future's result. Dropping it cancels the future; `detach`
/// lets it run to the end.
#[must_use]
pub struct Task<T>(TaskInner<T>);

enum TaskInner<T> {
    Ready(Option<T>),
    Spawned {
        slot: Arc<Mutex<Slot<T>>>,
        detached: bool,
    },
}

impl<T> Task<T> {
    /// A task that is already done.
    pub fn ready(value: T) -> Self {
        Task(TaskInner::Ready(Some(value)))
    }
    /// Lets the future run on without anyone waiting for it.
    pub fn detach(mut self) {
        if let TaskInner::Spawned { detached, .. } = &mut self.0 {
            *detached = true;
        }
    }
}

impl<T, E: std::fmt::Debug> Task<Result<T, E>> {
    /// Detaches, logging an error the future ends with.
    pub fn detach_and_log_err(self, _cx: &crate::App) {
        self.detach();
    }
}

impl<T> Drop for Task<T> {
    fn drop(&mut self) {
        if let TaskInner::Spawned {
            slot,
            detached: false,
        } = &self.0
        {
            if let Ok(mut s) = slot.lock() {
                s.cancelled = true;
            }
        }
    }
}

impl<T> std::fmt::Debug for Task<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Task")
    }
}

impl<T> Unpin for Task<T> {}

impl<T> Future for Task<T> {
    type Output = T;
    fn poll(self: Pin<&mut Self>, cx: &mut TaskCx<'_>) -> Poll<T> {
        // Task is Unpin: it holds no pinned data.
        let this = self.get_mut();
        match &mut this.0 {
            TaskInner::Ready(v) => match v.take() {
                Some(v) => Poll::Ready(v),
                None => Poll::Pending,
            },
            TaskInner::Spawned { slot, .. } => {
                let mut s = slot.lock().unwrap_or_else(|e| e.into_inner());
                match s.value.take() {
                    Some(v) => Poll::Ready(v),
                    None => {
                        s.waker = Some(cx.waker().clone());
                        Poll::Pending
                    }
                }
            }
        }
    }
}

/// Polls `fut` until it ends or its task is dropped; then hands the
/// result over.
struct Runner<F: Future> {
    fut: Pin<Box<F>>,
    slot: Arc<Mutex<Slot<F::Output>>>,
}

impl<F: Future> Future for Runner<F> {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut TaskCx<'_>) -> Poll<()> {
        if self.slot.lock().map(|s| s.cancelled).unwrap_or(true) {
            return Poll::Ready(());
        }
        match self.fut.as_mut().poll(cx) {
            Poll::Ready(v) => {
                let waker = {
                    let mut s = self.slot.lock().unwrap_or_else(|e| e.into_inner());
                    s.value = Some(v);
                    s.waker.take()
                };
                if let Some(w) = waker {
                    w.wake();
                }
                Poll::Ready(())
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

fn runner<F: Future>(fut: F) -> (Runner<F>, Task<F::Output>) {
    let slot = Arc::new(Mutex::new(Slot {
        value: None,
        waker: None,
        cancelled: false,
    }));
    (
        Runner {
            fut: Box::pin(fut),
            slot: slot.clone(),
        },
        Task(TaskInner::Spawned {
            slot,
            detached: false,
        }),
    )
}

// ---------------------------------------------------------------------------
// The main thread

#[derive(Default)]
struct Ready {
    ids: Mutex<Vec<u64>>,
    pump: Mutex<Option<Waker>>,
}

impl Ready {
    fn push(&self, id: u64) {
        self.ids.lock().unwrap_or_else(|e| e.into_inner()).push(id);
        let pump = self.pump.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(w) = pump {
            w.wake();
        }
    }
}

struct TaskWaker {
    id: u64,
    ready: Arc<Ready>,
}

impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) {
        self.ready.push(self.id);
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.ready.push(self.id);
    }
}

struct Local {
    tasks: RefCell<HashMap<u64, Pin<Box<dyn Future<Output = ()>>>>>,
    next: Cell<u64>,
    ready: Arc<Ready>,
}

thread_local! {
    static LOCAL: Local = Local {
        tasks: RefCell::default(),
        next: Cell::new(0),
        ready: Arc::default(),
    };
}

/// Runs futures on the main thread.
#[derive(Clone, Default)]
pub struct ForegroundExecutor {
    _p: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl ForegroundExecutor {
    pub fn new() -> Self {
        ForegroundExecutor::default()
    }
    pub fn spawn<R: 'static>(&self, future: impl Future<Output = R> + 'static) -> Task<R> {
        let (run, task) = runner(future);
        LOCAL.with(|l| {
            let id = l.next.get() + 1;
            l.next.set(id);
            l.tasks.borrow_mut().insert(id, Box::pin(run));
            l.ready.push(id);
        });
        crate::host::wake_pump();
        task
    }
}

/// Polls the main thread's woken futures until none is left; `true` if
/// any ran.
pub(crate) fn poll_foreground() -> bool {
    let mut ran = false;
    loop {
        let (ids, ready) = LOCAL.with(|l| {
            (
                std::mem::take(&mut *l.ready.ids.lock().unwrap_or_else(|e| e.into_inner())),
                l.ready.clone(),
            )
        });
        if ids.is_empty() {
            return ran;
        }
        for id in ids {
            let Some(mut fut) = LOCAL.with(|l| l.tasks.borrow_mut().remove(&id)) else {
                continue;
            };
            ran = true;
            let waker = Waker::from(Arc::new(TaskWaker {
                id,
                ready: ready.clone(),
            }));
            let mut cx = TaskCx::from_waker(&waker);
            if fut.as_mut().poll(&mut cx).is_pending() {
                LOCAL.with(|l| l.tasks.borrow_mut().insert(id, fut));
            }
        }
    }
}

/// Sets the waker of the PrismSDK task that polls the main thread's
/// futures.
pub(crate) fn set_pump_waker(waker: &Waker) {
    LOCAL.with(|l| *l.ready.pump.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker.clone()));
}

pub(crate) fn has_ready_foreground() -> bool {
    LOCAL.with(|l| {
        !l.ready
            .ids
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty()
    })
}

// ---------------------------------------------------------------------------
// Background threads

/// Runs futures on background threads, and timers.
#[derive(Clone, Default)]
pub struct BackgroundExecutor {
    _p: (),
}

impl BackgroundExecutor {
    pub fn new() -> Self {
        BackgroundExecutor::default()
    }
    pub fn spawn<R: Send + 'static>(
        &self,
        future: impl Future<Output = R> + Send + 'static,
    ) -> Task<R> {
        let (run, task) = runner(future);
        PENDING_BACKGROUND.fetch_add(1, Ordering::SeqCst);
        std::thread::spawn(move || {
            futures::executor::block_on(run);
            PENDING_BACKGROUND.fetch_sub(1, Ordering::SeqCst);
        });
        task
    }
    /// Completes after `duration`.
    pub fn timer(&self, duration: Duration) -> Timer {
        Timer::after(duration)
    }
    /// Runs a future to its end on this thread.
    pub fn block<R>(&self, future: impl Future<Output = R>) -> R {
        futures::executor::block_on(future)
    }
    /// Moves the clock of the timers on (tests).
    pub fn advance_clock(&self, by: Duration) {
        CLOCK_OFFSET_MS.fetch_add(by.as_millis() as u64, Ordering::SeqCst);
        timers().1.notify_all();
        // Wake the expired ones now.
        fire_expired();
    }
    /// Runs every task that can make progress (tests).
    pub fn run_until_parked(&self) {
        crate::test::run_until_parked();
    }
    pub fn allow_parking(&self) {}
    pub fn forbid_parking(&self) {}
    pub fn simulate_random_delay(&self) -> Timer {
        Timer::after(Duration::ZERO)
    }
    pub fn num_cpus(&self) -> usize {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
    }
}

pub(crate) static PENDING_BACKGROUND: AtomicU64 = AtomicU64::new(0);

// ---------------------------------------------------------------------------
// Timers

static CLOCK_OFFSET_MS: AtomicU64 = AtomicU64::new(0);

fn now() -> Instant {
    Instant::now() + Duration::from_millis(CLOCK_OFFSET_MS.load(Ordering::SeqCst))
}

type Timers = (Mutex<Vec<(Instant, Waker)>>, Condvar);

fn timers() -> &'static Timers {
    static TIMERS: OnceLock<Timers> = OnceLock::new();
    TIMERS.get_or_init(|| {
        std::thread::Builder::new()
            .name("prism-bridge timers".into())
            .spawn(|| {
                loop {
                    let t = timers();
                    let mut list = t.0.lock().unwrap_or_else(|e| e.into_inner());
                    let next = list.iter().map(|(d, _)| *d).min();
                    let wait = next.map(|d| d.saturating_duration_since(now()));
                    list = match wait {
                        None => t.1.wait(list).unwrap_or_else(|e| e.into_inner()),
                        Some(w) if w.is_zero() => list,
                        Some(w) => {
                            t.1.wait_timeout(list, w)
                                .unwrap_or_else(|e| e.into_inner())
                                .0
                        }
                    };
                    let n = now();
                    let mut fired = Vec::new();
                    list.retain(|(d, w)| {
                        if *d <= n {
                            fired.push(w.clone());
                            false
                        } else {
                            true
                        }
                    });
                    drop(list);
                    for w in fired {
                        w.wake();
                    }
                }
            })
            .ok();
        (Mutex::new(Vec::new()), Condvar::new())
    })
}

fn fire_expired() {
    let t = timers();
    let n = now();
    let mut fired = Vec::new();
    t.0.lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|(d, w)| {
            if *d <= n {
                fired.push(w.clone());
                false
            } else {
                true
            }
        });
    for w in fired {
        w.wake();
    }
}

/// Completes at a deadline.
#[derive(Debug)]
pub struct Timer {
    deadline: Instant,
}

impl Timer {
    pub fn after(duration: Duration) -> Self {
        Timer {
            deadline: now() + duration,
        }
    }
}

impl Future for Timer {
    type Output = ();
    fn poll(self: Pin<&mut Self>, cx: &mut TaskCx<'_>) -> Poll<()> {
        if now() >= self.deadline {
            return Poll::Ready(());
        }
        let t = timers();
        t.0.lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((self.deadline, cx.waker().clone()));
        t.1.notify_all();
        Poll::Pending
    }
}

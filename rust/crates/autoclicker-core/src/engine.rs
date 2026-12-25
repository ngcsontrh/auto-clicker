use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::models::ClickConfiguration;
use crate::platform::{MouseBackend, PlatformError};

pub const MINIMUM_RELEASE_GAP: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    RunningChanged(bool),
    Faulted(PlatformError),
}

struct EngineControl {
    running: bool,
    stop_requested: bool,
}

pub struct AutoClickEngine {
    mouse: Arc<dyn MouseBackend>,
    control: Arc<(Mutex<EngineControl>, Condvar)>,
    cancel_flag: Arc<AtomicBool>,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}

impl AutoClickEngine {
    pub fn new(mouse: Arc<dyn MouseBackend>) -> Self {
        Self {
            mouse,
            control: Arc::new((
                Mutex::new(EngineControl {
                    running: false,
                    stop_requested: false,
                }),
                Condvar::new(),
            )),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            worker: Mutex::new(None),
        }
    }

    pub fn is_running(&self) -> bool {
        self.control
            .0
            .lock()
            .map(|c| c.running)
            .unwrap_or(false)
    }

    pub fn start(
        &self,
        configuration: ClickConfiguration,
        on_event: impl Fn(EngineEvent) + Send + Sync + 'static,
    ) {
        let (lock, cvar) = &*self.control;
        {
            let mut state = match lock.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if state.running {
                return;
            }
            state.running = true;
            state.stop_requested = false;
        }
        self.cancel_flag.store(false, Ordering::SeqCst);
        cvar.notify_all();

        let on_event = Arc::new(on_event);
        on_event(EngineEvent::RunningChanged(true));

        let mouse = Arc::clone(&self.mouse);
        let control = Arc::clone(&self.control);
        let cancel_flag = Arc::clone(&self.cancel_flag);
        let handle = thread::Builder::new()
            .name("autoclick-engine".to_string())
            .spawn(move || {
                let mut completed_clicks: u64 = 0;
                let mut fault: Option<PlatformError> = None;

                while configuration.repeat_until_stopped
                    || completed_clicks < configuration.repeat_count
                {
                    if cancel_flag.load(Ordering::SeqCst) {
                        break;
                    }

                    let click_start = Instant::now();
                    match mouse.click(
                        configuration.button,
                        configuration.click_type,
                        configuration.fixed_position,
                        &cancel_flag,
                    ) {
                        Ok(()) => {
                            completed_clicks = completed_clicks.saturating_add(1);
                        }
                        Err(PlatformError::Cancelled) => break,
                        Err(err) => {
                            fault = Some(err);
                            break;
                        }
                    }

                    if !configuration.repeat_until_stopped
                        && completed_clicks >= configuration.repeat_count
                    {
                        break;
                    }

                    let target_interval = configuration.compute_next_interval();
                    let elapsed = click_start.elapsed();
                    let remaining = target_interval.saturating_sub(elapsed);
                    let delay = remaining.max(MINIMUM_RELEASE_GAP);

                    let (lock, cvar) = &*control;
                    if let Ok(state) = lock.lock() {
                        if !state.stop_requested {
                            let _ = cvar.wait_timeout_while(state, delay, |s| !s.stop_requested);
                        }
                    }
                }

                let (lock, _) = &*control;
                if let Ok(mut state) = lock.lock() {
                    state.running = false;
                    state.stop_requested = false;
                }
                cancel_flag.store(false, Ordering::SeqCst);

                if let Some(err) = fault {
                    on_event(EngineEvent::Faulted(err));
                }
                on_event(EngineEvent::RunningChanged(false));
            })
            .ok();

        if let Ok(mut slot) = self.worker.lock() {
            *slot = handle;
        }
    }

    pub fn request_stop(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        let (lock, cvar) = &*self.control;
        if let Ok(mut state) = lock.lock() {
            state.stop_requested = true;
        }
        cvar.notify_all();
    }

    pub fn wait(&self) {
        if let Ok(mut slot) = self.worker.lock() {
            if let Some(handle) = slot.take() {
                let _ = handle.join();
            }
        }
    }

    pub fn stop_and_wait(&self) {
        self.request_stop();
        self.wait();
    }
}

impl Drop for AutoClickEngine {
    fn drop(&mut self) {
        self.stop_and_wait();
    }
}

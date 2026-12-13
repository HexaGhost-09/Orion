//! Non-blocking timer task scheduler used by Orion's JavaScript host.
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

pub type TimerId = u64;
pub const MAX_TIMER_DELAY_MS: u64 = i32::MAX as u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadyTask {
    pub id: TimerId,
}

#[derive(Debug, Clone, Copy)]
struct Task {
    due: Duration,
    interval: Option<Duration>,
}

#[derive(Debug)]
pub struct TaskScheduler {
    origin: Instant,
    manual_offset: Duration,
    next_id: TimerId,
    tasks: BTreeMap<TimerId, Task>,
    stopped: bool,
}

impl Default for TaskScheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskScheduler {
    #[must_use]
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
            manual_offset: Duration::ZERO,
            next_id: 1,
            tasks: BTreeMap::new(),
            stopped: false,
        }
    }

    fn schedule(&mut self, delay: Duration, interval: Option<Duration>) -> Option<TimerId> {
        if self.stopped {
            return None;
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.tasks.insert(
            id,
            Task {
                due: self.now().saturating_add(delay),
                interval,
            },
        );
        Some(id)
    }

    pub fn schedule_timeout(&mut self, delay: Duration) -> Option<TimerId> {
        self.schedule(delay, None)
    }

    pub fn schedule_interval(&mut self, interval: Duration) -> Option<TimerId> {
        let interval = interval.max(Duration::from_millis(1));
        self.schedule(interval, Some(interval))
    }

    pub fn cancel(&mut self, id: TimerId) -> bool {
        self.tasks.remove(&id).is_some()
    }

    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.tasks.len()
    }

    pub fn advance_by(&mut self, elapsed: Duration) {
        self.manual_offset = self.manual_offset.saturating_add(elapsed);
    }

    #[must_use]
    pub fn now(&self) -> Duration {
        self.origin.elapsed().saturating_add(self.manual_offset)
    }

    /// Returns due work in deadline/FIFO order. Intervals skip missed ticks instead of
    /// accumulating a backlog after the host has been busy.
    pub fn take_ready(&mut self, limit: usize) -> Vec<ReadyTask> {
        let mut ready = Vec::new();
        if self.stopped {
            return ready;
        }
        let now = self.now();
        while ready.len() < limit {
            let next = self
                .tasks
                .iter()
                .filter(|(_, task)| task.due <= now)
                .min_by_key(|(id, task)| (task.due, **id))
                .map(|(id, task)| (*id, *task));
            let Some((id, task)) = next else {
                break;
            };
            if let Some(interval) = task.interval {
                if let Some(pending) = self.tasks.get_mut(&id) {
                    pending.due = now.saturating_add(interval);
                }
            } else {
                self.tasks.remove(&id);
            }
            ready.push(ReadyTask { id });
        }
        ready
    }

    pub fn shutdown(&mut self) {
        self.stopped = true;
        self.tasks.clear();
    }

    #[must_use]
    pub const fn is_stopped(&self) -> bool {
        self.stopped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_tasks_are_ordered_and_cancellable() {
        let mut scheduler = TaskScheduler::new();
        let later = scheduler
            .schedule_timeout(Duration::from_millis(20))
            .unwrap();
        let first = scheduler
            .schedule_timeout(Duration::from_millis(10))
            .unwrap();
        let second = scheduler
            .schedule_timeout(Duration::from_millis(10))
            .unwrap();
        assert!(scheduler.cancel(later));
        scheduler.advance_by(Duration::from_millis(10));
        assert_eq!(
            scheduler.take_ready(10),
            vec![ReadyTask { id: first }, ReadyTask { id: second }]
        );
    }

    #[test]
    fn intervals_do_not_accumulate_missed_ticks() {
        let mut scheduler = TaskScheduler::new();
        let id = scheduler
            .schedule_interval(Duration::from_millis(5))
            .unwrap();
        scheduler.advance_by(Duration::from_millis(50));
        assert_eq!(scheduler.take_ready(10), vec![ReadyTask { id }]);
        assert!(scheduler.take_ready(10).is_empty());
        scheduler.advance_by(Duration::from_millis(5));
        assert_eq!(scheduler.take_ready(10), vec![ReadyTask { id }]);
    }

    #[test]
    fn shutdown_discards_pending_tasks() {
        let mut scheduler = TaskScheduler::new();
        scheduler.schedule_timeout(Duration::ZERO);
        scheduler.shutdown();
        assert!(scheduler.take_ready(10).is_empty());
        assert!(scheduler.is_stopped());
    }
}

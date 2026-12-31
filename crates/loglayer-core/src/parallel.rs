//! 可配置并行度：引擎扫描任务统一经此线程池执行，映射宿主并发预算。

use crate::source::CoreError;
use rayon::ThreadPool;
use std::sync::{Arc, RwLock};

static POOL: RwLock<Option<Arc<ThreadPool>>> = RwLock::new(None);

/// 配置引擎并行线程上限（1..=32），运行时重建线程池以供后续任务使用。
pub fn configure_worker_limit(max_workers: usize) -> Result<usize, CoreError> {
    let workers = max_workers.clamp(1, 32);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .thread_name(|index| format!("loglayer-worker-{index}"))
        .build()
        .map_err(|error| CoreError::InvalidData(format!("failed to build worker pool: {error}")))?;
    let mut guard = POOL.write().unwrap();
    *guard = Some(Arc::new(pool));
    Ok(workers)
}

/// 当前生效的并行线程数（未显式配置时为 rayon 默认并行度）。
pub fn current_worker_limit() -> usize {
    let guard = POOL.read().unwrap();
    if let Some(pool) = guard.as_ref() {
        pool.current_num_threads()
    } else {
        rayon::current_num_threads()
    }
}

/// 向当前配置的引擎线程池异步投递任务（不阻塞调用线程）；未配置时使用 rayon 全局池。
pub fn spawn<F>(f: F)
where
    F: FnOnce() + Send + 'static,
{
    let pool = POOL.read().ok().and_then(|guard| guard.clone());
    match pool {
        Some(pool) => pool.spawn(f),
        None => rayon::spawn(f),
    }
}

/// 在配置的引擎线程池中执行并行计算；未配置时沿用 rayon 默认全局池。
pub fn install<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    let pool = POOL.read().ok().and_then(|guard| guard.clone());
    match pool {
        Some(pool) => pool.install(f),
        None => f(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rayon::prelude::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn configure_worker_limit_bounds_and_applies_to_tasks() {
        assert_eq!(configure_worker_limit(0).unwrap(), 1);
        assert_eq!(configure_worker_limit(99).unwrap(), 32);
        assert_eq!(configure_worker_limit(3).unwrap(), 3);
        assert_eq!(current_worker_limit(), 3);
        let hits = AtomicUsize::new(0);
        install(|| {
            (0..64).into_par_iter().for_each(|_| {
                hits.fetch_add(1, Ordering::Relaxed);
            });
        });
        assert_eq!(hits.load(Ordering::Relaxed), 64);
        assert_eq!(configure_worker_limit(4).unwrap(), 4);
    }

    #[test]
    fn spawn_runs_task_on_configured_pool() {
        assert_eq!(configure_worker_limit(2).unwrap(), 2);
        let (tx, rx) = std::sync::mpsc::channel();
        spawn(move || {
            let name = std::thread::current()
                .name()
                .unwrap_or_default()
                .to_string();
            let _ = tx.send(name);
        });
        let name = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("spawn 任务应在受控池上执行");
        assert!(
            name.starts_with("loglayer-worker-"),
            "spawn 必须使用配置的引擎线程池，实际线程: {name}"
        );
        assert_eq!(configure_worker_limit(4).unwrap(), 4);
    }
}

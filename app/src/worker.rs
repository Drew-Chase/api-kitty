use async_channel::{Receiver, Sender, bounded, unbounded};
use gpui_kit::BackgroundExecutor;

type Job<S> = Box<dyn FnOnce(&mut S) + Send>;

pub struct Worker<S> {
    jobs: Sender<Job<S>>,
}

impl<S> Clone for Worker<S> {
    fn clone(&self) -> Self {
        Self {
            jobs: self.jobs.clone(),
        }
    }
}

impl<S: Send + 'static> Worker<S> {
    pub fn new(mut state: S, executor: &BackgroundExecutor) -> Self {
        let (jobs, queue) = unbounded::<Job<S>>();
        executor
            .spawn(async move {
                while let Ok(job) = queue.recv().await {
                    job(&mut state);
                }
            })
            .detach();
        Self { jobs }
    }

    pub fn run<T: Send + 'static>(&self, job: impl FnOnce(&mut S) -> T + Send + 'static) -> Reply<T> {
        let (answer, reply) = bounded(1);
        let queued = self.jobs.try_send(Box::new(move |state| {
            let _ = answer.try_send(job(state));
        }));
        if queued.is_err() {
            tracing::error!("a background worker has stopped");
        }
        Reply(reply)
    }
}

pub struct Reply<T>(Receiver<T>);

impl<T> Reply<T> {
    pub async fn wait(self) -> Option<T> {
        self.0.recv().await.ok()
    }
}

#[cfg(test)]
#[path = "../tests/worker.rs"]
mod tests;

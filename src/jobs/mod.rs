use crate::batch::BatchRequest;
use crate::services::http::AsyncHttpService;
use tokio::sync::mpsc::{self, Sender, Receiver};
use std::sync::Arc;

pub struct JobQueue {
    sender: Sender<BatchRequest>,
}

impl JobQueue {
    pub fn new(buffer: usize) -> (Self, Receiver<BatchRequest>) {
        let (tx, rx) = mpsc::channel(buffer);
        (Self { sender: tx }, rx)
    }

    pub async fn enqueue(&self, req: BatchRequest) -> Result<(), String> {
        self.sender.send(req).await.map_err(|e| e.to_string())
    }

    /// Start a worker that processes requests using the provided service.
    pub async fn start_worker(mut receiver: Receiver<BatchRequest>, svc: Arc<AsyncHttpService>) {
        tokio::spawn(async move {
            while let Some(req) = receiver.recv().await {
                // For robustness, swallow errors but log to DB via service
                let _ = svc.request(&req.method, &req.url, req.body).await;
            }
        });
    }
}

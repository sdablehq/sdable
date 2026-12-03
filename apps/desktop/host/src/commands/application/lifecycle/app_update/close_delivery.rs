use tokio::sync::oneshot;

type Delivery<T> = (T, oneshot::Sender<()>);

pub(super) async fn send<T>(sender: Option<oneshot::Sender<Delivery<T>>>, value: T) -> bool {
    let (receipt, received) = oneshot::channel();
    sender.is_some_and(|sender| sender.send((value, receipt)).is_ok()) && received.await.is_ok()
}

pub(super) async fn receive<T>(
    receiver: oneshot::Receiver<Delivery<T>>,
) -> Result<T, oneshot::error::RecvError> {
    let (value, receipt) = receiver.await?;
    let _ = receipt.send(());
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn queued_close_result_is_owned_until_observed_or_abandoned() {
        let (sender, receiver) = oneshot::channel();
        let delivered = send(Some(sender), 1);
        tokio::pin!(delivered);
        tokio::select! {
            biased;
            _ = &mut delivered => panic!("close result acknowledged before receipt"),
            _ = std::future::ready(()) => {}
        }
        drop(receiver);
        assert!(!delivered.await);

        let (sender, receiver) = oneshot::channel();
        let (observed, received) = tokio::join!(send(Some(sender), 2), receive(receiver));
        assert!(observed);
        assert_eq!(received.unwrap(), 2);
    }
}

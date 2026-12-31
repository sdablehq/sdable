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

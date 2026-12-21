//! B97, B100, B101. Count bytes at innk's TCP sockets in the isolated benchmark only.
use crate::{Config, theme::Theme, web};
use axum::serve::{Listener, ListenerExt};
use std::{
    io::{self, IoSlice},
    net::SocketAddr,
    path::Path,
    pin::Pin,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    task::{Context, Poll, ready},
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::{TcpListener, TcpStream},
};

static RX: AtomicU64 = AtomicU64::new(0);
static TX: AtomicU64 = AtomicU64::new(0);
static CONNECTIONS: AtomicU64 = AtomicU64::new(0);

struct Meter<T>(T);

impl Listener for Meter<TcpListener> {
    type Io = Meter<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        let (stream, addr) = Listener::accept(&mut self.0).await;
        (Meter(stream), addr)
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.0.local_addr()
    }
}

impl AsyncRead for Meter<TcpStream> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        ready!(Pin::new(&mut self.0).poll_read(cx, buf))?;
        RX.fetch_add((buf.filled().len() - before) as u64, Relaxed);
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for Meter<TcpStream> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let n = ready!(Pin::new(&mut self.0).poll_write(cx, buf))?;
        TX.fetch_add(n as u64, Relaxed);
        Poll::Ready(Ok(n))
    }

    fn is_write_vectored(&self) -> bool {
        self.0.is_write_vectored()
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let n = ready!(Pin::new(&mut self.0).poll_write_vectored(cx, bufs))?;
        TX.fetch_add(n as u64, Relaxed);
        Poll::Ready(Ok(n))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "started by tools/benchmark_world.py in a temporary directory"]
async fn b97_traffic() -> anyhow::Result<()> {
    if std::env::var_os("INNK_WORLD_BENCHMARK").is_none() {
        return Ok(());
    }
    let config = Config::load("config.toml")?;
    let theme = Theme::load(&Path::new("themes").join(&config.theme))?;
    let (public, _) = web::routers(config, theme)?;
    let listener = Meter(TcpListener::bind("127.0.0.1:0").await?).tap_io(|_| {
        CONNECTIONS.fetch_add(1, Relaxed);
    });
    let addr = listener.local_addr()?;
    let server = axum::serve(
        listener,
        public.into_make_service_with_connect_info::<SocketAddr>(),
    );
    tokio::spawn(server.into_future());
    eprintln!("http://{addr}");
    // The driver samples both counters via pipes, without extra HTTP requests.
    for line in io::stdin().lines() {
        line?;
        eprintln!(
            "{} {} {}",
            TX.load(Relaxed),
            RX.load(Relaxed),
            CONNECTIONS.load(Relaxed)
        );
    }
    Ok(())
}

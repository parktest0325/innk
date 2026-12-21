//! B91. Linux process control for one working directory. No PID files or shell commands.
use anyhow::{Context, Result, bail, ensure};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
            net::{UnixListener, UnixStream},
            process::CommandExt,
        },
    },
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread::sleep,
    time::{Duration, Instant},
};

const SOCKET: &str = ".innk.sock";
const WAIT: Duration = Duration::from_secs(44);
static CLOSING: AtomicBool = AtomicBool::new(false);

extern "C" fn shutdown(_: libc::c_int) {
    CLOSING.store(true, Ordering::Relaxed);
}

fn stopped(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
    )
}

fn request(op: &str) -> Result<Option<String>> {
    let mut client = match UnixStream::connect(SOCKET) {
        Ok(client) => client,
        Err(e) if stopped(&e) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    client.set_read_timeout(Some(WAIT))?;
    client.write_all(format!("{op} innk").as_bytes())?;
    client.shutdown(std::net::Shutdown::Write)?;
    let mut reply = String::new();
    client.take(96).read_to_string(&mut reply)?;
    ensure!(
        !reply.is_empty(),
        "실행기 응답이 없습니다. innk.log를 확인하세요."
    );
    Ok(Some(reply))
}

pub fn command(cmd: &str, rest: &[String], default: &str) -> Result<()> {
    let config = match rest {
        [] => default,
        [flag, path] if flag == "--config" && matches!(cmd, "start" | "__supervise") => path,
        _ => bail!("사용법: innk start [--config 경로] | restart | status | stop"),
    };
    if cmd == "__supervise" {
        return supervise(config);
    }
    let op = if cmd == "start" { "status" } else { cmd };
    let reply = match request(op)? {
        Some(reply) => reply,
        None if cmd == "stop" => "stopped".into(),
        None if cmd == "status" => bail!("stopped"),
        None => {
            let log = OpenOptions::new()
                .create(true)
                .append(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open("innk.log")?;
            ensure!(log.metadata()?.is_file(), "innk.log 파일을 확인하세요.");
            let mut manager = Command::new(env::current_exe()?);
            manager
                .args(["__supervise", "--config", config])
                .stdin(Stdio::null())
                .stderr(log)
                .stdout(Stdio::piped());
            // SAFETY: only async-signal-safe system calls between fork and exec.
            unsafe {
                manager.pre_exec(|| {
                    if libc::setsid() == -1 {
                        return Err(io::Error::last_os_error());
                    }
                    libc::umask(0o077);
                    Ok(())
                });
            }
            let mut child = manager.spawn()?;
            ready(&mut child, WAIT).context("시작 실패. innk.log를 확인하세요.")?
        }
    };
    ensure!(
        reply.starts_with("running ") || (cmd == "stop" && reply == "stopped"),
        "작업 실패: {reply}. innk.log를 확인하세요."
    );
    println!("{reply}");
    Ok(())
}

// The supervisor and the worker each report exactly one short line to their parent.
fn ready(child: &mut Child, timeout: Duration) -> Result<String> {
    let pipe = child
        .stdout
        .take()
        .context("시작 응답 파이프가 없습니다.")?;
    let mut fd = libc::pollfd {
        fd: pipe.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let mut line = String::new();
    // SAFETY: fd points to one live pollfd and pipe stays open throughout the call.
    if unsafe { libc::poll(&mut fd, 1, timeout.as_millis() as i32) } > 0 {
        BufReader::new(pipe).read_line(&mut line)?;
    }
    if line.starts_with("running ") && child.try_wait()?.is_none() {
        return Ok(line.trim().to_owned());
    }
    let _ = child.kill();
    let _ = child.wait();
    bail!("서버가 준비되지 않았습니다.")
}

struct Worker(Child);
impl Drop for Worker {
    fn drop(&mut self) {
        // Only signal our own unreaped child, including on socket or startup errors.
        if matches!(self.0.try_wait(), Ok(None)) {
            // SAFETY: an unreaped child PID cannot have been reused.
            unsafe {
                libc::kill(self.0.id() as i32, libc::SIGTERM);
            }
            for _ in 0..100 {
                if matches!(self.0.try_wait(), Ok(Some(_))) {
                    return;
                }
                sleep(Duration::from_millis(50));
            }
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

struct Site<'a> {
    exe: PathBuf,
    config: &'a str,
}
impl Site<'_> {
    fn process(&self, action: &str) -> Command {
        let mut cmd = Command::new(&self.exe);
        cmd.args([action, "--config", self.config])
            .stdin(Stdio::null());
        let parent = std::process::id() as i32;
        // SAFETY: Linux syscalls only. Do not orphan a worker if the supervisor dies.
        unsafe {
            cmd.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) == -1 {
                    return Err(io::Error::last_os_error());
                }
                if libc::getppid() != parent {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
        cmd
    }

    fn validate(&self) -> Result<()> {
        let mut check = Worker(self.process("check").stdout(Stdio::null()).spawn()?);
        let deadline = Instant::now() + Duration::from_secs(19);
        loop {
            if let Some(result) = check.0.try_wait()? {
                ensure!(result.success(), "사이트 검증 실패");
                return Ok(());
            }
            ensure!(Instant::now() < deadline, "검증 시간 초과");
            sleep(Duration::from_millis(50));
        }
    }

    fn spawn(&self) -> Result<Worker> {
        let mut worker = Worker(
            self.process("serve")
                .env("INNK_SUPERVISED", "1")
                .stdout(Stdio::piped())
                .spawn()?,
        );
        ready(&mut worker.0, Duration::from_secs(18))?;
        Ok(worker)
    }
}

struct Control(UnixListener);
impl Control {
    fn bind() -> Result<Self> {
        if let Ok(meta) = fs::symlink_metadata(SOCKET) {
            ensure!(
                meta.file_type().is_socket()
                    && meta.uid() == unsafe { libc::geteuid() }
                    && UnixStream::connect(SOCKET).is_err_and(|e| stopped(&e)),
                "기존 제어 소켓을 확인하세요."
            );
            fs::remove_file(SOCKET)?;
        }
        let control = Self(UnixListener::bind(SOCKET)?);
        fs::set_permissions(SOCKET, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
        control.0.set_nonblocking(true)?;
        Ok(control)
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        if let Ok(meta) = fs::symlink_metadata(SOCKET)
            && meta.file_type().is_socket()
        {
            let _ = fs::remove_file(SOCKET);
        }
    }
}

fn supervise(config: &str) -> Result<()> {
    let lock = File::open(".")?;
    lock.try_lock()
        .context("이 사이트의 실행기가 이미 시작 중입니다.")?;
    // SAFETY: handlers only set an atomic shutdown flag in this single-threaded manager.
    unsafe {
        libc::signal(libc::SIGTERM, shutdown as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, shutdown as *const () as libc::sighandler_t);
    }
    let site = Site {
        exe: env::current_exe()?,
        config,
    };
    site.validate()?;
    let control = Control::bind()?;
    let mut child = site.spawn()?;
    writeln!(io::stdout(), "running {}", child.0.id())?;
    let mut failures = Vec::new();
    while !CLOSING.load(Ordering::Relaxed) {
        if let Some(exit) = child.0.try_wait()? {
            eprintln!("innk 종료: {exit}");
            failures.retain(|time: &Instant| time.elapsed() < Duration::from_secs(90));
            ensure!(failures.len() < 3, "반복 종료로 자동 복구 중단");
            failures.push(Instant::now());
            sleep(Duration::from_secs(2));
            site.validate()?;
            child = site.spawn()?;
        }
        let mut client = match control.0.accept() {
            Ok((client, _)) => client,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        client.set_read_timeout(Some(Duration::from_secs(3)))?;
        let mut data = [0; 96];
        let Ok(n) = client.read(&mut data) else {
            continue;
        };
        let op = &data[..n];
        match op {
            b"stop innk" => {
                drop(child);
                drop(control);
                drop(lock);
                let _ = client.write_all(b"stopped");
                return Ok(());
            }
            b"restart innk" => {
                if let Err(e) = site.validate() {
                    eprintln!("{e:#}");
                    let _ = client.write_all(b"validation_failed");
                    continue;
                }
                drop(child);
                child = site.spawn()?;
            }
            b"status innk" => {}
            _ => continue,
        }
        let _ = write!(client, "running {}", child.0.id());
    }
    Ok(())
}

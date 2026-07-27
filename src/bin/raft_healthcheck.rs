use clap::{Parser, ValueEnum};
use raft_core::rpc::{RaftServiceClient, RaftStatus};
use std::time::Duration;
use tarpc::{client, context, tokio_serde::formats::Json};

#[derive(Clone, Debug, ValueEnum)]
enum Mode {
    Live,
    Ready,
}

#[derive(Parser, Debug)]
struct Args {
    #[arg(long, default_value = "127.0.0.1:8000")]
    addr: String,

    #[arg(long, value_enum)]
    mode: Mode,
}

#[tokio::main]
async fn main() {
    let args = Args::parse();

    match check(args.addr, args.mode).await {
        Ok(status) => {
            println!(
                "ok node={} role={} term={} leader={:?} connected_peers={}/{}",
                status.node_id,
                status.role,
                status.current_term,
                status.current_leader,
                status.connected_peers,
                status.cluster_size.saturating_sub(1)
            );
        }
        Err(e) => {
            eprintln!("not ok: {}", e);
            std::process::exit(1);
        }
    }
}

async fn check(addr: String, mode: Mode) -> anyhow::Result<RaftStatus> {
    let transport = tokio::time::timeout(
        Duration::from_millis(800),
        tarpc::serde_transport::tcp::connect(addr.as_str(), Json::default),
    )
    .await
    .map_err(|_| anyhow::anyhow!("timed out connecting to {}", addr))??;

    let client = RaftServiceClient::new(client::Config::default(), transport).spawn();

    let mut ctx = context::current();
    ctx.deadline = std::time::Instant::now() + Duration::from_millis(800);

    let status = client.status(ctx).await?;

    match mode {
        Mode::Live => {
            if status.role == "unavailable" {
                anyhow::bail!("raft actor is unavailable");
            }
            Ok(status)
        }
        Mode::Ready => {
            if is_ready(&status) {
                Ok(status)
            } else {
                anyhow::bail!(
                    "node is not ready yet: role={} leader={:?} connected_peers={} cluster_size={}",
                    status.role,
                    status.current_leader,
                    status.connected_peers,
                    status.cluster_size
                );
            }
        }
    }
}

fn is_ready(status: &RaftStatus) -> bool {
    if status.cluster_size <= 1 {
        return status.role == "leader";
    }

    match status.role.as_str() {
        "leader" => {
            let quorum = status.cluster_size / 2 + 1;
            status.connected_peers + 1 >= quorum
        }
        "follower" => status.current_leader.is_some(),
        _ => false,
    }
}

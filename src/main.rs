use anyhow::Result;
use clap::{Parser, Subcommand};
use std::sync::Arc;
use tracing::{error, info};
use tracing_subscriber::{fmt, EnvFilter};

mod api;
mod config;
mod dashboard;
mod db;
mod error;
mod manager;
mod protocols;
mod telegram;
mod tracker;
mod utils;

pub use config::AppConfig;
pub use error::AppError;

/// KatsuTunnel — Production VPS Tunnel Management
#[derive(Parser)]
#[command(
    name = "katsu-tunnel",
    version = "1.0.0",
    about = "KatsuTunnel VPN Management"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
    /// Config file path
    #[arg(short, long, default_value = "/etc/katsu-tunnel/config.toml")]
    config: String,
}

#[derive(Subcommand)]
enum Commands {
    /// Run the server (default)
    Serve,
    /// Run database migrations
    Migrate,
    /// Generate a new API token
    GenToken {
        #[arg(short, long)]
        name: String,
        #[arg(short, long, default_value = "admin")]
        role: String,
    },
    /// Print example config
    InitConfig,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Load env
    dotenv::dotenv().ok();

    // Init tracing
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("katsu_tunnel=info,tower_http=debug"));
    fmt()
        .with_env_filter(filter)
        .with_target(true)
        .compact()
        .init();

    let cli = Cli::parse();

    match cli.command.unwrap_or(Commands::Serve) {
        Commands::Serve => {
            info!("🚀 Starting KatsuTunnel v1.0.0");
            run_server(&cli.config).await?;
        }
        Commands::Migrate => {
            info!("Running database migrations...");
            let cfg = AppConfig::load(&cli.config)?;
            let pool = db::connect(&cfg.database_url).await?;
            db::migrate(&pool).await?;
            info!("✅ Migrations complete");
        }
        Commands::GenToken { name, role } => {
            let token = utils::crypto::generate_api_token();
            let hash = utils::crypto::sha256_hex(&token);
            println!("Token Name : {}", name);
            println!("Role       : {}", role);
            println!("Token      : {}", token);
            println!("SHA256Hash : {}", hash);
            println!("\nAdd to DB:");
            println!(
                "INSERT INTO api_tokens(name,token_hash,role) VALUES('{}','{}','{}');",
                name, hash, role
            );
        }
        Commands::InitConfig => {
            println!("{}", AppConfig::example_toml());
        }
    }

    Ok(())
}

async fn run_server(config_path: &str) -> Result<()> {
    // Load config
    let cfg = Arc::new(AppConfig::load(config_path)?);

    // Connect DB
    let pool = db::connect(&cfg.database_url).await?;
    db::migrate(&pool).await?;
    info!("✅ Database ready: {}", &cfg.database_url);

    // Build shared app state
    let state = Arc::new(api::AppState::new(cfg.clone(), pool.clone()).await?);

    // Start background workers
    let manager = manager::AccountManager::new(state.clone());
    tokio::spawn(async move {
        if let Err(e) = manager.run().await {
            error!("AccountManager error: {e}");
        }
    });

    // Start Telegram bot if configured
    if !cfg.telegram_token.is_empty() {
        let tg_state = state.clone();
        tokio::spawn(async move {
            telegram::run_bot(tg_state).await;
        });
    }

    // Start optional built-in protocol relays
    let noobz_state = state.clone();
    tokio::spawn(async move {
        if let Err(e) = protocols::noobzvpn::run_server(noobz_state).await {
            error!("NoobzVPN server error: {e}");
        }
    });

    let udp_state = state.clone();
    tokio::spawn(async move {
        if let Err(e) = protocols::udpzivpn::run_server(udp_state).await {
            error!("UDP-ZIVPN server error: {e}");
        }
    });

    // Start REST API + WebSocket + Dashboard
    let addr = format!("{}:{}", cfg.listen_addr, cfg.listen_port);
    info!("🌐 API listening on http://{}", addr);

    let router = api::build_router(state.clone());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;

    Ok(())
}

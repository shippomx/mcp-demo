//! 以太坊钱包管理服务器
//! 
//! 提供基于 MCP 协议和 HTTP API 的钱包管理服务

mod basic_wallet;
mod mcp_server;
mod erc20;
mod uniswapv2;

use crate::basic_wallet::BasicWalletManager;
use crate::mcp_server::{start_mcp_server_with_instance, WalletMcpServer};
use crate::erc20::ERC20Manager;
use crate::uniswapv2::UniswapV2Manager;
use clap::Parser;
use std::path::PathBuf;
use std::sync::Arc;
use std::str::FromStr;
use tracing::{info, error};

/// 命令行参数
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// 钱包存储路径
    #[arg(short, long, default_value = "./wallets")]
    wallet_path: PathBuf,

        /// MCP 服务器端口
        #[arg(short, long, default_value = "8081")]
        mcp_port: u16,

        /// 日志级别
        #[arg(short, long, default_value = "info")]
        log_level: String,

        /// RPC URL
        #[arg(long, default_value = "http://127.0.0.1:8545")]
        rpc_url: String,

        /// 私钥（用于ERC20操作）
    #[arg(long)]
    private_key: Option<String>,

    /// 测试模式：直接部署ERC20合约
    #[arg(long)]
    test_deploy: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // 解析命令行参数
    let args = Args::parse();

    // 初始化日志
    tracing_subscriber::fmt()
        .with_env_filter(format!("{}={}", env!("CARGO_PKG_NAME"), args.log_level))
        .init();

        info!("Starting Ethereum Wallet Management Server");
        info!("Wallet storage path: {:?}", args.wallet_path);
        info!("MCP server port: {}", args.mcp_port);
        info!("RPC URL: {}", args.rpc_url);

        // 创建钱包管理器
        let wallet_manager = Arc::new(BasicWalletManager::new(args.wallet_path.clone()));

        // 加载现有钱包
        if let Err(e) = wallet_manager.load_wallets_from_storage().await {
            error!("Failed to load wallets from storage: {}", e);
        } else {
            info!("Loaded {} wallets from storage", wallet_manager.wallet_count().await);
        }

    // 创建ERC20管理器（如果提供了私钥）
    let (erc20_manager, uniswap_manager) = if let Some(private_key) = args.private_key {
        info!("Initializing ERC20 and Uniswap managers with provided private key");
        let erc20_mgr = ERC20Manager::new(args.rpc_url.clone(), private_key.clone())?;
        let uniswap_mgr = UniswapV2Manager::new(args.rpc_url.clone(), private_key)?;
        (Some(erc20_mgr), Some(uniswap_mgr))
    } else {
        info!("No private key provided, ERC20 and Uniswap features will be disabled");
        (None, None)
    };

    // 测试模式：直接部署ERC20合约
    if args.test_deploy {
        if let Some(erc20_manager) = erc20_manager {
                info!("=== 测试ERC20合约部署 ===");
                
                let address = erc20_manager.deploy_contract(
                    "Test Token".to_string(),
                    "TEST".to_string(),
                    alloy::primitives::U256::from(1000000),
                ).await?;
                
                info!("✅ ERC20合约部署成功！");
                info!("合约地址: {:?}", address);
                
                // 连接到已部署的合约
                let contract = erc20_manager.connect_to_contract(address).await?;
                
                // 查询余额
                info!("查询合约创建者余额...");
                let balance = contract.balance_of(crate::erc20::BalanceRequest {
                    address: alloy::primitives::Address::from_str("0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266")?,
                }).await?;
                
                info!("创建者余额: {}", balance);
                return Ok(());
            } else {
                error!("测试模式需要提供私钥");
                return Err("Test mode requires private key".into());
            }
        }

        // 创建MCP服务器
        let mut mcp_server = WalletMcpServer::new(wallet_manager.clone());
        if let Some(erc20_manager) = erc20_manager {
            mcp_server = mcp_server.with_erc20_manager(erc20_manager);
        }
        if let Some(uniswap_manager) = uniswap_manager {
            mcp_server = mcp_server.with_uniswap_manager(uniswap_manager);
        }

        // 启动 MCP 服务器
        let mcp_handle = tokio::spawn(async move {
            if let Err(e) = start_mcp_server_with_instance(mcp_server, args.mcp_port).await {
                error!("MCP server error: {}", e);
            }
        });

    info!("Server started successfully!");
    info!("MCP server running on port: {}", args.mcp_port);

    // 等待服务器运行
    tokio::select! {
        _ = mcp_handle => {
            error!("MCP server stopped unexpectedly");
        }
    }

    Ok(())
}
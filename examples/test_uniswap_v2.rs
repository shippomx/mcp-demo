//! Uniswap V2 集成测试示例
//! 
//! 测试功能：
//! 1. 部署两个 ERC20 代币
//! 2. 创建流动性池
//! 3. 添加流动性（查看前后状态）
//! 4. 执行代币兑换（查看前后状态）

use alloy::primitives::U256;
use ethereum_mcp_server::uniswapv2::UniswapV2Manager;
use ethereum_mcp_server::erc20::ERC20Manager;
use eyre::Result;
use std::str::FromStr;
use tracing::{info, Level};

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_max_level(Level::INFO)
        .with_target(false)
        .init();

    info!("========================================");
    info!("  Uniswap V2 集成测试");
    info!("========================================");

    // 配置
    let rpc_url = "http://localhost:8545";
    let private_key = "0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80";

    // 创建管理器
    info!("\n[1] 初始化管理器");
    let uniswap_mgr = UniswapV2Manager::new(rpc_url.to_string(), private_key.to_string())?;
    let erc20_mgr = ERC20Manager::new(rpc_url.to_string(), private_key.to_string())?;
    info!("✓ 管理器初始化完成");

    // 部署两个测试代币
    info!("\n[2] 部署测试代币");
    info!("正在部署 TokenA...");
    let token_a = erc20_mgr
        .deploy_token("TokenA".to_string(), "TKA".to_string(), 18)
        .await?;
    info!("✓ TokenA 部署完成: {:?}", token_a);

    info!("正在部署 TokenB...");
    let token_b = erc20_mgr
        .deploy_token("TokenB".to_string(), "TKB".to_string(), 18)
        .await?;
    info!("✓ TokenB 部署完成: {:?}", token_b);

    // 铸造代币
    info!("\n[3] 铸造测试代币");
    let mint_amount = U256::from_str("1000000000000000000000")?; // 1000 tokens
    
    info!("铸造 TokenA...");
    erc20_mgr.mint_tokens(token_a, mint_amount).await?;
    let balance_a = erc20_mgr.get_balance(token_a).await?;
    info!("✓ TokenA 铸造完成，余额: {}", balance_a);

    info!("铸造 TokenB...");
    erc20_mgr.mint_tokens(token_b, mint_amount).await?;
    let balance_b = erc20_mgr.get_balance(token_b).await?;
    info!("✓ TokenB 铸造完成，余额: {}", balance_b);

    // 创建流动性池
    info!("\n[4] 创建流动性池");
    let pair_address = uniswap_mgr.create_or_get_pair(token_a, token_b).await?;
    info!("✓ 流动性池创建成功: {:?}", pair_address);

    // 查看池子初始状态
    info!("\n[5] 查看流动性池初始状态");
    let pair_info = uniswap_mgr.get_pair_info(token_a, token_b).await?;
    if let Some(info) = pair_info {
        info!("  池子地址: {:?}", info.pair_address);
        info!("  TokenA 储备量: {}", info.reserve_a);
        info!("  TokenB 储备量: {}", info.reserve_b);
    }

    // 添加流动性
    info!("\n[6] 添加流动性");
    let liquidity_a = U256::from_str("10000000000000000000")?; // 10 tokens
    let liquidity_b = U256::from_str("20000000000000000000")?; // 20 tokens
    
    info!("添加流动性: {} TokenA + {} TokenB", liquidity_a, liquidity_b);
    let tx_hash = uniswap_mgr
        .add_liquidity(token_a, token_b, liquidity_a, liquidity_b, 1)
        .await?;
    info!("✓ 添加流动性交易已发送: {:?}", tx_hash);

    // 等待交易确认
    info!("等待交易确认...");
    tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;

    // 查看池子添加流动性后的状态
    info!("\n[7] 查看流动性池（添加流动性后）");
    let pair_info_after = uniswap_mgr.get_pair_info(token_a, token_b).await?;
    if let Some(ref info) = pair_info_after {
        info!("  池子地址: {:?}", info.pair_address);
        info!("  TokenA 储备量: {}", info.reserve_a);
        info!("  TokenB 储备量: {}", info.reserve_b);
        
        // 计算价格
        if info.reserve_a > U256::ZERO && info.reserve_b > U256::ZERO {
            // 价格 = reserve_b / reserve_a
            let price_b_per_a = info.reserve_b.saturating_mul(U256::from(1_000_000)) / info.reserve_a;
            let price_a_per_b = info.reserve_a.saturating_mul(U256::from(1_000_000)) / info.reserve_b;
            info!("  TokenB/TokenA 价格: {} (scaled by 1M)", price_b_per_a);
            info!("  TokenA/TokenB 价格: {} (scaled by 1M)", price_a_per_b);
        }
    }

    // 查看余额
    info!("\n[8] 查看代币余额（兑换前）");
    let balance_a_before = erc20_mgr.get_balance(token_a).await?;
    let balance_b_before = erc20_mgr.get_balance(token_b).await?;
    info!("  TokenA 余额: {}", balance_a_before);
    info!("  TokenB 余额: {}", balance_b_before);

    // 执行代币兑换
    info!("\n[9] 执行代币兑换");
    let swap_amount = U256::from_str("1000000000000000000")?; // 1 token
    info!("用 {} TokenA 兑换 TokenB", swap_amount);
    
    let swap_tx = uniswap_mgr
        .swap_tokens(token_a, token_b, swap_amount, 1)
        .await?;
    info!("✓ 兑换交易已发送: {:?}", swap_tx);

    // 等待交易确认
    info!("等待交易确认...");
    tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;

    // 查看池子兑换后的状态
    info!("\n[10] 查看流动性池（兑换后）");
    let pair_info_final = uniswap_mgr.get_pair_info(token_a, token_b).await?;
    if let Some(ref info) = pair_info_final {
        info!("  池子地址: {:?}", info.pair_address);
        info!("  TokenA 储备量: {}", info.reserve_a);
        info!("  TokenB 储备量: {}", info.reserve_b);
        
        // 计算价格
        if info.reserve_a > U256::ZERO && info.reserve_b > U256::ZERO {
            let price_b_per_a = info.reserve_b.saturating_mul(U256::from(1_000_000)) / info.reserve_a;
            let price_a_per_b = info.reserve_a.saturating_mul(U256::from(1_000_000)) / info.reserve_b;
            info!("  TokenB/TokenA 价格: {} (scaled by 1M)", price_b_per_a);
            info!("  TokenA/TokenB 价格: {} (scaled by 1M)", price_a_per_b);
        }
        
        // 与添加流动性后比较
        if let Some(ref info_after) = pair_info_after {
            info!("\n  变化:");
            let delta_a = if info.reserve_a > info_after.reserve_a {
                info.reserve_a - info_after.reserve_a
            } else {
                info_after.reserve_a - info.reserve_a
            };
            let delta_b = if info.reserve_b > info_after.reserve_b {
                info.reserve_b - info_after.reserve_b
            } else {
                info_after.reserve_b - info.reserve_b
            };
            info!("  TokenA 储备量变化: {}", delta_a);
            info!("  TokenB 储备量变化: {}", delta_b);
        }
    }

    // 查看最终余额
    info!("\n[11] 查看代币余额（兑换后）");
    let balance_a_after = erc20_mgr.get_balance(token_a).await?;
    let balance_b_after = erc20_mgr.get_balance(token_b).await?;
    info!("  TokenA 余额: {}", balance_a_after);
    info!("  TokenB 余额: {}", balance_b_after);
    
    info!("\n  变化:");
    info!("  TokenA 余额变化: {}", balance_a_before.saturating_sub(balance_a_after));
    info!("  TokenB 余额变化: {}", balance_b_after.saturating_sub(balance_b_before));

    info!("\n========================================");
    info!("  ✨ 测试完成！");
    info!("========================================");

    Ok(())
}


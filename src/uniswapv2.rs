//! Uniswap V2 交互模块
//! 
//! 提供 Uniswap V2 的交易对创建、流动性添加、代币兑换等功能

use alloy::{
    primitives::{Address, U256, Bytes},
    signers::local::PrivateKeySigner,
};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use eyre::Result;
use tracing::{info, debug, warn};
use reqwest::Client;

/// Uniswap V2 主网合约地址常量
pub const UNISWAP_V2_ROUTER_ADDRESS: &str = "0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D";
pub const UNISWAP_V2_FACTORY_ADDRESS: &str = "0x5C69bEe701ef814a2B6a3EDD4B1652CB9cc5aA6f";
pub const WETH_ADDRESS: &str = "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2";

/// 交易对信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairInfo {
    pub pair_address: Address,
    pub token_a: Address,
    pub token_b: Address,
    pub reserve_a: U256,
    pub reserve_b: U256,
}

/// 添加流动性请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddLiquidityRequest {
    pub token_a: Address,
    pub token_b: Address,
    pub amount_a_desired: U256,
    pub amount_b_desired: U256,
    pub amount_a_min: U256,
    pub amount_b_min: U256,
    pub deadline: u64,
}

/// 代币兑换请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapRequest {
    pub amount_in: U256,
    pub amount_out_min: U256,
    pub path: Vec<Address>,
    pub deadline: u64,
}

/// Uniswap V2 Factory 合约交互
#[derive(Debug, Clone)]
pub struct UniswapV2Factory {
    factory_address: Address,
    rpc_url: String,
    private_key: String,
}

impl UniswapV2Factory {
    /// 创建新的 Factory 实例
    pub fn new(rpc_url: String, private_key: String) -> Result<Self> {
        let factory_address = Address::from_str(UNISWAP_V2_FACTORY_ADDRESS)?;
        Ok(Self {
            factory_address,
            rpc_url,
            private_key,
        })
    }

    /// 获取交易对地址
    /// 
    /// 调用 Factory.getPair(address tokenA, address tokenB)
    pub async fn get_pair(&self, token_a: Address, token_b: Address) -> Result<Option<Address>> {
        info!("查询交易对: {:?} <-> {:?}", token_a, token_b);
        
        // 编码 getPair 函数调用
        let call_data = self.encode_get_pair_call(token_a, token_b)?;
        
        let client = Client::new();
        let call_request = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "eth_call",
            "params": [{
                "to": format!("{:?}", self.factory_address),
                "data": call_data
            }, "latest"],
            "id": 1
        });
        
        let response = client
            .post(&self.rpc_url)
            .json(&call_request)
            .send()
            .await?;
        
        let result: serde_json::Value = response.json().await?;
        
        if let Some(data) = result["result"].as_str() {
            // 解析返回的地址
            if data.len() >= 66 {
                let address_hex = &data[data.len() - 40..];
                let pair_address = Address::from_str(&format!("0x{}", address_hex))?;
                
                // 检查是否为零地址
                if pair_address == Address::ZERO {
                    info!("交易对不存在");
                    Ok(None)
                } else {
                    info!("找到交易对地址: {:?}", pair_address);
                    Ok(Some(pair_address))
                }
            } else {
                Ok(None)
            }
        } else {
            Err(eyre::eyre!("查询交易对失败: {:?}", result))
        }
    }

    /// 创建新的交易对
    /// 
    /// 调用 Factory.createPair(address tokenA, address tokenB)
    pub async fn create_pair(&self, token_a: Address, token_b: Address) -> Result<Address> {
        info!("创建交易对: {:?} <-> {:?}", token_a, token_b);
        
        // 首先检查交易对是否已存在
        if let Some(existing_pair) = self.get_pair(token_a, token_b).await? {
            info!("交易对已存在，地址: {:?}", existing_pair);
            return Ok(existing_pair);
        }
        
        // 编码 createPair 函数调用
        let call_data = self.encode_create_pair_call(token_a, token_b)?;
        
        let client = Client::new();
        let from_address = self.get_signer_address()?;
        
        let tx_request = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "eth_sendTransaction",
            "params": [{
                "from": format!("{:?}", from_address),
                "to": format!("{:?}", self.factory_address),
                "data": call_data,
                "gas": "0x500000"
            }],
            "id": 1
        });
        
        let response = client
            .post(&self.rpc_url)
            .json(&tx_request)
            .send()
            .await?;
        
        let result: serde_json::Value = response.json().await?;
        
        if let Some(tx_hash) = result["result"].as_str() {
            info!("交易对创建交易已发送: {}", tx_hash);
            
            // 等待交易确认并重试多次查询
            for i in 0..10 {
                tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                
                // 尝试查询交易对地址
                if let Some(pair_address) = self.get_pair(token_a, token_b).await? {
                    info!("交易对创建成功，地址: {:?}", pair_address);
                    return Ok(pair_address);
                }
                
                debug!("第 {} 次查询未找到交易对，继续等待...", i + 1);
            }
            
            Err(eyre::eyre!("交易对创建超时，无法查询到新创建的交易对"))
        } else {
            Err(eyre::eyre!("创建交易对失败: {:?}", result))
        }
    }

    /// 编码 getPair 函数调用
    /// getPair(address,address) - 函数选择器: 0xe6a43905
    fn encode_get_pair_call(&self, token_a: Address, token_b: Address) -> Result<String> {
        let selector = "0xe6a43905";
        
        // 编码参数 - 两个地址
        let mut token_a_bytes = [0u8; 32];
        token_a_bytes[12..32].copy_from_slice(token_a.as_slice());
        let token_a_hex = hex::encode(token_a_bytes);
        
        let mut token_b_bytes = [0u8; 32];
        token_b_bytes[12..32].copy_from_slice(token_b.as_slice());
        let token_b_hex = hex::encode(token_b_bytes);
        
        Ok(format!("{}{}{}", selector, token_a_hex, token_b_hex))
    }

    /// 编码 createPair 函数调用
    /// createPair(address,address) - 函数选择器: 0xc9c65396
    fn encode_create_pair_call(&self, token_a: Address, token_b: Address) -> Result<String> {
        let selector = "0xc9c65396";
        
        // 编码参数 - 两个地址
        let mut token_a_bytes = [0u8; 32];
        token_a_bytes[12..32].copy_from_slice(token_a.as_slice());
        let token_a_hex = hex::encode(token_a_bytes);
        
        let mut token_b_bytes = [0u8; 32];
        token_b_bytes[12..32].copy_from_slice(token_b.as_slice());
        let token_b_hex = hex::encode(token_b_bytes);
        
        Ok(format!("{}{}{}", selector, token_a_hex, token_b_hex))
    }

    /// 获取签名者地址
    fn get_signer_address(&self) -> Result<Address> {
        let signer: PrivateKeySigner = self.private_key.parse()?;
        Ok(signer.address())
    }
}

/// Uniswap V2 Pair 合约交互
#[derive(Debug, Clone)]
pub struct UniswapV2Pair {
    pair_address: Address,
    rpc_url: String,
}

impl UniswapV2Pair {
    /// 创建新的 Pair 实例
    pub fn new(pair_address: Address, rpc_url: String) -> Self {
        Self {
            pair_address,
            rpc_url,
        }
    }

    /// 获取储备量
    /// 
    /// 调用 Pair.getReserves() 返回 (uint112 reserve0, uint112 reserve1, uint32 blockTimestampLast)
    pub async fn get_reserves(&self) -> Result<(U256, U256, u32)> {
        info!("查询交易对储备量: {:?}", self.pair_address);
        
        // 编码 getReserves 函数调用
        let call_data = "0x0902f1ac"; // getReserves() 函数选择器
        
        let client = Client::new();
        let call_request = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "eth_call",
            "params": [{
                "to": format!("{:?}", self.pair_address),
                "data": call_data
            }, "latest"],
            "id": 1
        });
        
        let response = client
            .post(&self.rpc_url)
            .json(&call_request)
            .send()
            .await?;
        
        let result: serde_json::Value = response.json().await?;
        
        if let Some(data) = result["result"].as_str() {
            if data == "0x" || data.len() < 194 {
                warn!("交易对储备量为空或格式不正确");
                return Ok((U256::ZERO, U256::ZERO, 0));
            }
            
            // 解析返回数据: 3个32字节的值
            // reserve0 (112 bits), reserve1 (112 bits), blockTimestampLast (32 bits)
            let reserve0_hex = &data[2..66];
            let reserve1_hex = &data[66..130];
            let timestamp_hex = &data[130..194];
            
            let reserve0 = U256::from_str_radix(reserve0_hex, 16)?;
            let reserve1 = U256::from_str_radix(reserve1_hex, 16)?;
            let timestamp = u32::from_str_radix(&timestamp_hex[timestamp_hex.len() - 8..], 16)?;
            
            info!("储备量 - Reserve0: {}, Reserve1: {}, 时间戳: {}", reserve0, reserve1, timestamp);
            
            Ok((reserve0, reserve1, timestamp))
        } else {
            Err(eyre::eyre!("查询储备量失败: {:?}", result))
        }
    }

    /// 获取代币0地址
    pub async fn token0(&self) -> Result<Address> {
        let call_data = "0x0dfe1681"; // token0() 函数选择器
        
        let client = Client::new();
        let call_request = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "eth_call",
            "params": [{
                "to": format!("{:?}", self.pair_address),
                "data": call_data
            }, "latest"],
            "id": 1
        });
        
        let response = client
            .post(&self.rpc_url)
            .json(&call_request)
            .send()
            .await?;
        
        let result: serde_json::Value = response.json().await?;
        
        if let Some(data) = result["result"].as_str() {
            let address_hex = &data[data.len() - 40..];
            Ok(Address::from_str(&format!("0x{}", address_hex))?)
        } else {
            Err(eyre::eyre!("查询 token0 失败: {:?}", result))
        }
    }

    /// 获取代币1地址
    pub async fn token1(&self) -> Result<Address> {
        let call_data = "0xd21220a7"; // token1() 函数选择器
        
        let client = Client::new();
        let call_request = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "eth_call",
            "params": [{
                "to": format!("{:?}", self.pair_address),
                "data": call_data
            }, "latest"],
            "id": 1
        });
        
        let response = client
            .post(&self.rpc_url)
            .json(&call_request)
            .send()
            .await?;
        
        let result: serde_json::Value = response.json().await?;
        
        if let Some(data) = result["result"].as_str() {
            let address_hex = &data[data.len() - 40..];
            Ok(Address::from_str(&format!("0x{}", address_hex))?)
        } else {
            Err(eyre::eyre!("查询 token1 失败: {:?}", result))
        }
    }
}

/// Uniswap V2 Router 合约交互
#[derive(Debug, Clone)]
pub struct UniswapV2Router {
    router_address: Address,
    rpc_url: String,
    private_key: String,
}

impl UniswapV2Router {
    /// 创建新的 Router 实例
    pub fn new(rpc_url: String, private_key: String) -> Result<Self> {
        let router_address = Address::from_str(UNISWAP_V2_ROUTER_ADDRESS)?;
        Ok(Self {
            router_address,
            rpc_url,
            private_key,
        })
    }

    /// 添加流动性
    /// 
    /// 调用 Router.addLiquidity(
    ///     address tokenA,
    ///     address tokenB,
    ///     uint amountADesired,
    ///     uint amountBDesired,
    ///     uint amountAMin,
    ///     uint amountBMin,
    ///     address to,
    ///     uint deadline
    /// )
    pub async fn add_liquidity(&self, request: AddLiquidityRequest) -> Result<Bytes> {
        info!(
            "添加流动性: {:?} ({}) + {:?} ({})",
            request.token_a, request.amount_a_desired,
            request.token_b, request.amount_b_desired
        );
        
        // 首先授权代币
        info!("授权代币 A: {:?}", request.token_a);
        self.approve_token(request.token_a, request.amount_a_desired * U256::from(2)).await?;
        
        info!("授权代币 B: {:?}", request.token_b);
        self.approve_token(request.token_b, request.amount_b_desired * U256::from(2)).await?;
        
        // 编码 addLiquidity 函数调用
        let call_data = self.encode_add_liquidity_call(&request)?;
        
        let client = Client::new();
        let from_address = self.get_signer_address()?;
        
        let tx_request = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "eth_sendTransaction",
            "params": [{
                "from": format!("{:?}", from_address),
                "to": format!("{:?}", self.router_address),
                "data": call_data,
                "gas": "0x500000"
            }],
            "id": 1
        });
        
        let response = client
            .post(&self.rpc_url)
            .json(&tx_request)
            .send()
            .await?;
        
        let result: serde_json::Value = response.json().await?;
        
        if let Some(tx_hash) = result["result"].as_str() {
            info!("添加流动性交易已发送: {}", tx_hash);
            Ok(Bytes::from_str(tx_hash)?)
        } else {
            Err(eyre::eyre!("添加流动性失败: {:?}", result))
        }
    }

    /// 代币兑换 - 精确输入
    /// 
    /// 调用 Router.swapExactTokensForTokens(
    ///     uint amountIn,
    ///     uint amountOutMin,
    ///     address[] calldata path,
    ///     address to,
    ///     uint deadline
    /// )
    pub async fn swap_exact_tokens_for_tokens(&self, request: SwapRequest) -> Result<Bytes> {
        info!(
            "执行代币兑换: {} -> 至少 {}",
            request.amount_in, request.amount_out_min
        );
        
        // 授权输入代币
        if let Some(token_in) = request.path.first() {
            info!("授权输入代币: {:?}", token_in);
            self.approve_token(*token_in, request.amount_in).await?;
        }
        
        // 编码 swapExactTokensForTokens 函数调用
        let call_data = self.encode_swap_exact_tokens_call(&request)?;
        
        let client = Client::new();
        let from_address = self.get_signer_address()?;
        
        let tx_request = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "eth_sendTransaction",
            "params": [{
                "from": format!("{:?}", from_address),
                "to": format!("{:?}", self.router_address),
                "data": call_data,
                "gas": "0x500000"
            }],
            "id": 1
        });
        
        let response = client
            .post(&self.rpc_url)
            .json(&tx_request)
            .send()
            .await?;
        
        let result: serde_json::Value = response.json().await?;
        
        if let Some(tx_hash) = result["result"].as_str() {
            info!("代币兑换交易已发送: {}", tx_hash);
            Ok(Bytes::from_str(tx_hash)?)
        } else {
            Err(eyre::eyre!("代币兑换失败: {:?}", result))
        }
    }

    /// 授权代币给 Router
    async fn approve_token(&self, token: Address, amount: U256) -> Result<()> {
        debug!("授权代币 {:?} 数量: {}", token, amount);
        
        // 编码 approve(address spender, uint256 amount) 调用
        let selector = "0x095ea7b3";
        
        let mut spender_bytes = [0u8; 32];
        spender_bytes[12..32].copy_from_slice(self.router_address.as_slice());
        let spender_hex = hex::encode(spender_bytes);
        
        let amount_hex = format!("{:064x}", amount);
        let call_data = format!("{}{}{}", selector, spender_hex, amount_hex);
        
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()?;
        let from_address = self.get_signer_address()?;
        
        // 重试最多3次
        let mut last_error = None;
        for attempt in 1..=3 {
            let tx_request = serde_json::json!({
                "jsonrpc": "2.0",
                "method": "eth_sendTransaction",
                "params": [{
                    "from": format!("{:?}", from_address),
                    "to": format!("{:?}", token),
                    "data": call_data,
                    "gas": "0x100000"
                }],
                "id": 1
            });
            
            match client
                .post(&self.rpc_url)
                .json(&tx_request)
                .send()
                .await
            {
                Ok(response) => {
                    match response.json::<serde_json::Value>().await {
                        Ok(result) => {
                            if result["result"].is_string() {
                                debug!("代币授权成功");
                                // 等待交易确认
                                tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
                                return Ok(());
                            } else {
                                last_error = Some(format!("代币授权失败: {:?}", result));
                            }
                        }
                        Err(e) => {
                            last_error = Some(format!("解析响应失败: {}", e));
                            if attempt < 3 {
                                tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
                            }
                        }
                    }
                }
                Err(e) => {
                    last_error = Some(format!("请求失败: {}", e));
                    if attempt < 3 {
                        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
                    }
                }
            }
        }
        
        Err(eyre::eyre!("代币授权失败（重试3次后）: {}", last_error.unwrap_or_else(|| "未知错误".to_string())))
    }

    /// 编码 addLiquidity 函数调用
    /// addLiquidity(address,address,uint256,uint256,uint256,uint256,address,uint256)
    /// 函数选择器: 0xe8e33700
    fn encode_add_liquidity_call(&self, request: &AddLiquidityRequest) -> Result<String> {
        let selector = "0xe8e33700";
        let from_address = self.get_signer_address()?;
        
        // 编码8个参数
        let mut encoded = String::from(selector);
        
        // 1. tokenA (address)
        let mut token_a_bytes = [0u8; 32];
        token_a_bytes[12..32].copy_from_slice(request.token_a.as_slice());
        encoded.push_str(&hex::encode(token_a_bytes));
        
        // 2. tokenB (address)
        let mut token_b_bytes = [0u8; 32];
        token_b_bytes[12..32].copy_from_slice(request.token_b.as_slice());
        encoded.push_str(&hex::encode(token_b_bytes));
        
        // 3. amountADesired (uint256)
        encoded.push_str(&format!("{:064x}", request.amount_a_desired));
        
        // 4. amountBDesired (uint256)
        encoded.push_str(&format!("{:064x}", request.amount_b_desired));
        
        // 5. amountAMin (uint256)
        encoded.push_str(&format!("{:064x}", request.amount_a_min));
        
        // 6. amountBMin (uint256)
        encoded.push_str(&format!("{:064x}", request.amount_b_min));
        
        // 7. to (address)
        let mut to_bytes = [0u8; 32];
        to_bytes[12..32].copy_from_slice(from_address.as_slice());
        encoded.push_str(&hex::encode(to_bytes));
        
        // 8. deadline (uint256)
        encoded.push_str(&format!("{:064x}", request.deadline));
        
        Ok(encoded)
    }

    /// 编码 swapExactTokensForTokens 函数调用
    /// swapExactTokensForTokens(uint256,uint256,address[],address,uint256)
    /// 函数选择器: 0x38ed1739
    fn encode_swap_exact_tokens_call(&self, request: &SwapRequest) -> Result<String> {
        let selector = "0x38ed1739";
        let from_address = self.get_signer_address()?;
        
        let mut encoded = String::from(selector);
        
        // 1. amountIn (uint256)
        encoded.push_str(&format!("{:064x}", request.amount_in));
        
        // 2. amountOutMin (uint256)
        encoded.push_str(&format!("{:064x}", request.amount_out_min));
        
        // 3. path (address[]) - 动态数组，需要偏移量
        // 偏移量指向 path 数据的起始位置（5个参数 * 32字节 = 160 = 0xa0）
        encoded.push_str(&format!("{:064x}", 0xa0));
        
        // 4. to (address)
        let mut to_bytes = [0u8; 32];
        to_bytes[12..32].copy_from_slice(from_address.as_slice());
        encoded.push_str(&hex::encode(to_bytes));
        
        // 5. deadline (uint256)
        encoded.push_str(&format!("{:064x}", request.deadline));
        
        // 编码 path 数组
        // 数组长度
        encoded.push_str(&format!("{:064x}", request.path.len()));
        
        // 数组元素
        for address in &request.path {
            let mut addr_bytes = [0u8; 32];
            addr_bytes[12..32].copy_from_slice(address.as_slice());
            encoded.push_str(&hex::encode(addr_bytes));
        }
        
        Ok(encoded)
    }

    /// 获取签名者地址
    fn get_signer_address(&self) -> Result<Address> {
        let signer: PrivateKeySigner = self.private_key.parse()?;
        Ok(signer.address())
    }

    /// 获取 Router 地址
    pub fn address(&self) -> Address {
        self.router_address
    }
}

/// Uniswap V2 管理器 - 统一管理 Factory、Router 和 Pair
#[derive(Debug, Clone)]
pub struct UniswapV2Manager {
    factory: UniswapV2Factory,
    router: UniswapV2Router,
    rpc_url: String,
}

impl UniswapV2Manager {
    /// 创建新的 Uniswap V2 管理器
    pub fn new(rpc_url: String, private_key: String) -> Result<Self> {
        let factory = UniswapV2Factory::new(rpc_url.clone(), private_key.clone())?;
        let router = UniswapV2Router::new(rpc_url.clone(), private_key)?;
        
        Ok(Self {
            factory,
            router,
            rpc_url,
        })
    }

    /// 创建或获取交易对
    pub async fn create_or_get_pair(&self, token_a: Address, token_b: Address) -> Result<Address> {
        info!("创建或获取交易对: {:?} <-> {:?}", token_a, token_b);
        
        // 首先尝试获取已存在的交易对
        if let Some(pair_address) = self.factory.get_pair(token_a, token_b).await? {
            info!("交易对已存在: {:?}", pair_address);
            Ok(pair_address)
        } else {
            // 如果不存在则创建新交易对
            info!("交易对不存在，正在创建...");
            self.factory.create_pair(token_a, token_b).await
        }
    }

    /// 获取交易对信息
    pub async fn get_pair_info(&self, token_a: Address, token_b: Address) -> Result<Option<PairInfo>> {
        info!("正在查询交易对信息: {:?} <-> {:?}", token_a, token_b);
        
        match self.factory.get_pair(token_a, token_b).await {
            Ok(Some(pair_address)) => {
                info!("找到交易对地址: {:?}", pair_address);
                let pair = UniswapV2Pair::new(pair_address, self.rpc_url.clone());
                
                match pair.get_reserves().await {
                    Ok((reserve0, reserve1, _)) => {
                        info!("成功获取储备量: {} / {}", reserve0, reserve1);
                        
                        // 获取 token0 来确定储备量顺序
                        match pair.token0().await {
                            Ok(token0) => {
                                let (reserve_a, reserve_b) = if token0 == token_a {
                                    (reserve0, reserve1)
                                } else {
                                    (reserve1, reserve0)
                                };
                                
                                Ok(Some(PairInfo {
                                    pair_address,
                                    token_a,
                                    token_b,
                                    reserve_a,
                                    reserve_b,
                                }))
                            }
                            Err(e) => {
                                warn!("获取 token0 失败: {}", e);
                                // 如果无法获取 token0，假设顺序正确
                                Ok(Some(PairInfo {
                                    pair_address,
                                    token_a,
                                    token_b,
                                    reserve_a: reserve0,
                                    reserve_b: reserve1,
                                }))
                            }
                        }
                    }
                    Err(e) => {
                        warn!("获取储备量失败: {}", e);
                        Err(e)
                    }
                }
            }
            Ok(None) => {
                info!("交易对不存在");
                Ok(None)
            }
            Err(e) => {
                warn!("查询交易对失败: {}", e);
                Err(e)
            }
        }
    }

    /// 添加流动性
    pub async fn add_liquidity(
        &self,
        token_a: Address,
        token_b: Address,
        amount_a: U256,
        amount_b: U256,
        slippage_percent: u8,
    ) -> Result<Bytes> {
        info!("添加流动性: {} token_a + {} token_b", amount_a, amount_b);
        
        // 计算最小数量（考虑滑点）
        let amount_a_min = amount_a * U256::from(100 - slippage_percent) / U256::from(100);
        let amount_b_min = amount_b * U256::from(100 - slippage_percent) / U256::from(100);
        
        // 设置截止时间（当前时间 + 5分钟）
        let deadline = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs() + 300;
        
        let request = AddLiquidityRequest {
            token_a,
            token_b,
            amount_a_desired: amount_a,
            amount_b_desired: amount_b,
            amount_a_min,
            amount_b_min,
            deadline,
        };
        
        self.router.add_liquidity(request).await
    }

    /// 代币兑换
    pub async fn swap_tokens(
        &self,
        token_in: Address,
        token_out: Address,
        amount_in: U256,
        _slippage_percent: u8,
    ) -> Result<Bytes> {
        info!("执行代币兑换: {} token_in -> token_out", amount_in);
        
        // 构建交易路径
        let path = vec![token_in, token_out];
        
        // 这里简化处理，实际应该根据储备量计算预期输出
        // amount_out_min = amount_in * price * (1 - slippage)
        // TODO: 实现基于滑点的最小输出计算
        let amount_out_min = U256::ZERO;
        
        // 设置截止时间
        let deadline = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs() + 300;
        
        let request = SwapRequest {
            amount_in,
            amount_out_min,
            path,
            deadline,
        };
        
        self.router.swap_exact_tokens_for_tokens(request).await
    }

    /// 获取 Factory 实例
    pub fn factory(&self) -> &UniswapV2Factory {
        &self.factory
    }

    /// 获取 Router 实例
    pub fn router(&self) -> &UniswapV2Router {
        &self.router
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_uniswap_addresses() {
        assert_eq!(
            UNISWAP_V2_ROUTER_ADDRESS,
            "0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D"
        );
        assert_eq!(
            UNISWAP_V2_FACTORY_ADDRESS,
            "0x5C69bEe701ef814a2B6a3EDD4B1652CB9cc5aA6f"
        );
    }

    #[tokio::test]
    async fn test_manager_creation() {
        let manager = UniswapV2Manager::new(
            "http://localhost:8545".to_string(),
            "0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80".to_string(),
        );
        
        assert!(manager.is_ok());
    }
}


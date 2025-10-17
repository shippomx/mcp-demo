//! MCP 服务器
//! 
//! 提供钱包管理的 MCP 协议接口

use crate::basic_wallet::BasicWalletManager;
use crate::erc20::{ERC20Manager, TransferRequest, BalanceRequest};
use crate::uniswapv2::UniswapV2Manager;
use ethereum_types::Address;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;
use std::str::FromStr;
use tracing::{error, info};

/// MCP 请求
#[derive(Debug, Deserialize)]
pub struct McpRequest {
    pub jsonrpc: String,
    pub id: u64,
    pub method: String,
    pub params: Option<serde_json::Value>,
}

/// MCP 响应
#[derive(Debug, Serialize)]
pub struct McpResponse {
    pub jsonrpc: String,
    pub id: u64,
    pub result: Option<serde_json::Value>,
    pub error: Option<McpError>,
}

/// MCP 错误
#[derive(Debug, Serialize)]
pub struct McpError {
    pub code: i32,
    pub message: String,
}

/// MCP 工具定义
#[derive(Debug, Serialize)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}

/// MCP 钱包管理服务器
#[derive(Debug, Clone)]
pub struct WalletMcpServer {
    wallet_manager: Arc<BasicWalletManager>,
    erc20_manager: Option<Arc<Mutex<ERC20Manager>>>,
    uniswap_manager: Option<Arc<Mutex<UniswapV2Manager>>>,
}

impl WalletMcpServer {
    pub fn new(wallet_manager: Arc<BasicWalletManager>) -> Self {
        Self { 
            wallet_manager,
            erc20_manager: None,
            uniswap_manager: None,
        }
    }

    pub fn with_erc20_manager(mut self, erc20_manager: ERC20Manager) -> Self {
        self.erc20_manager = Some(Arc::new(Mutex::new(erc20_manager)));
        self
    }

    pub fn with_uniswap_manager(mut self, uniswap_manager: UniswapV2Manager) -> Self {
        self.uniswap_manager = Some(Arc::new(Mutex::new(uniswap_manager)));
        self
    }

    /// 获取所有可用的 MCP 工具
    pub fn get_tools() -> Vec<McpTool> {
        vec![
            McpTool {
                name: "create_wallet".to_string(),
                description: "创建新钱包".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "wallet_type": {
                            "type": "string",
                            "enum": ["generate", "private_key", "mnemonic"],
                            "description": "钱包类型"
                        },
                        "name": {
                            "type": "string",
                            "description": "钱包名称（可选）"
                        },
                        "private_key": {
                            "type": "string",
                            "description": "私钥（private_key 类型时必需）"
                        },
                        "mnemonic": {
                            "type": "string",
                            "description": "助记词（mnemonic 类型时必需）"
                        },
                        "passphrase": {
                            "type": "string",
                            "description": "助记词密码（可选）"
                        },
                        "derivation_path": {
                            "type": "string",
                            "description": "派生路径（可选）"
                        },
                        "index": {
                            "type": "number",
                            "description": "钱包索引（可选，默认0）"
                        }
                    },
                    "required": ["wallet_type"]
                }),
            },
            McpTool {
                name: "list_wallets".to_string(),
                description: "列出所有钱包".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {}
                }),
            },
            McpTool {
                name: "get_wallet".to_string(),
                description: "获取钱包详情".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "address": {
                            "type": "string",
                            "description": "钱包地址"
                        }
                    },
                    "required": ["address"]
                }),
            },
            McpTool {
                name: "delete_wallet".to_string(),
                description: "删除钱包".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "address": {
                            "type": "string",
                            "description": "钱包地址"
                        }
                    },
                    "required": ["address"]
                }),
            },
            McpTool {
                name: "sign_message".to_string(),
                description: "签名消息".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "address": {
                            "type": "string",
                            "description": "钱包地址"
                        },
                        "message": {
                            "type": "string",
                            "description": "要签名的消息"
                        }
                    },
                    "required": ["address", "message"]
                }),
            },
            McpTool {
                name: "deploy_erc20".to_string(),
                description: "部署ERC20代币合约".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "name": {
                            "type": "string",
                            "description": "代币名称"
                        },
                        "symbol": {
                            "type": "string",
                            "description": "代币符号"
                        },
                        "initial_supply": {
                            "type": "string",
                            "description": "初始供应量"
                        }
                    },
                    "required": ["name", "symbol", "initial_supply"]
                }),
            },
            McpTool {
                name: "transfer_erc20".to_string(),
                description: "转账ERC20代币".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "contract_address": {
                            "type": "string",
                            "description": "合约地址"
                        },
                        "to": {
                            "type": "string",
                            "description": "接收者地址"
                        },
                        "amount": {
                            "type": "string",
                            "description": "转账数量"
                        }
                    },
                    "required": ["contract_address", "to", "amount"]
                }),
            },
            McpTool {
                name: "balance_erc20".to_string(),
                description: "查询ERC20代币余额".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "contract_address": {
                            "type": "string",
                            "description": "合约地址"
                        },
                        "address": {
                            "type": "string",
                            "description": "查询地址"
                        }
                    },
                    "required": ["contract_address", "address"]
                }),
            },
            McpTool {
                name: "get_uniswap_pair_info".to_string(),
                description: "获取Uniswap V2交易对的储备量和价格信息".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "token_a": {
                            "type": "string",
                            "description": "代币A地址"
                        },
                        "token_b": {
                            "type": "string",
                            "description": "代币B地址"
                        },
                        "decimals_a": {
                            "type": "number",
                            "description": "代币A小数位数（可选，默认18）"
                        },
                        "decimals_b": {
                            "type": "number",
                            "description": "代币B小数位数（可选，默认18）"
                        }
                    },
                    "required": ["token_a", "token_b"]
                }),
            },
            McpTool {
                name: "uniswap_add_liquidity".to_string(),
                description: "向Uniswap V2交易对添加流动性".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "token_a": {
                            "type": "string",
                            "description": "代币A地址"
                        },
                        "token_b": {
                            "type": "string",
                            "description": "代币B地址"
                        },
                        "amount_a": {
                            "type": "string",
                            "description": "代币A数量（原始值，包含精度）"
                        },
                        "amount_b": {
                            "type": "string",
                            "description": "代币B数量（原始值，包含精度）"
                        },
                        "slippage_percent": {
                            "type": "number",
                            "description": "滑点百分比（可选，默认1）"
                        }
                    },
                    "required": ["token_a", "token_b", "amount_a", "amount_b"]
                }),
            },
            McpTool {
                name: "uniswap_swap_tokens".to_string(),
                description: "在Uniswap V2交易对中兑换代币".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "token_in": {
                            "type": "string",
                            "description": "输入代币地址"
                        },
                        "token_out": {
                            "type": "string",
                            "description": "输出代币地址"
                        },
                        "amount_in": {
                            "type": "string",
                            "description": "输入数量（原始值，包含精度）"
                        },
                        "slippage_percent": {
                            "type": "number",
                            "description": "滑点百分比（可选，默认5）"
                        }
                    },
                    "required": ["token_in", "token_out", "amount_in"]
                }),
            },
            McpTool {
                name: "get_balance".to_string(),
                description: "查询ETH或ERC20代币余额".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "address": {
                            "type": "string",
                            "description": "钱包地址"
                        },
                        "token_address": {
                            "type": "string",
                            "description": "代币合约地址（可选，不提供则查询ETH余额）"
                        }
                    },
                    "required": ["address"]
                }),
            },
            McpTool {
                name: "get_token_price".to_string(),
                description: "从Uniswap V2获取代币价格".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "token_address": {
                            "type": "string",
                            "description": "代币地址"
                        },
                        "quote_token": {
                            "type": "string",
                            "description": "报价代币地址（可选，默认WETH）"
                        },
                        "decimals_token": {
                            "type": "number",
                            "description": "代币精度（可选，默认18）"
                        },
                        "decimals_quote": {
                            "type": "number",
                            "description": "报价代币精度（可选，默认18）"
                        }
                    },
                    "required": ["token_address"]
                }),
            },
        ]
    }

    /// 处理 MCP 请求
    pub async fn handle_request(&self, request: McpRequest) -> Result<McpResponse, Box<dyn std::error::Error + Send + Sync>> {
        match request.method.as_str() {
            "tools/list" => {
                Ok(McpResponse {
                    jsonrpc: "2.0".to_string(),
                    id: request.id,
                    result: Some(serde_json::json!({
                        "tools": Self::get_tools()
                    })),
                    error: None,
                })
            }
            "tools/call" => {
                if let Some(params) = request.params {
                    let tool_name = params.get("name")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing tool name")?;
                    
                    let arguments = params.get("arguments")
                        .and_then(|v| v.as_object())
                        .ok_or("Missing arguments")?;

                    let result = self.execute_tool(tool_name, arguments).await?;
                    
                    Ok(McpResponse {
                        jsonrpc: "2.0".to_string(),
                        id: request.id,
                        result: Some(serde_json::json!({
                            "content": [{
                                "type": "text",
                                "text": result
                            }]
                        })),
                        error: None,
                    })
                } else {
                    Err("Missing parameters".into())
                }
            }
            _ => {
                Ok(McpResponse {
                    jsonrpc: "2.0".to_string(),
                    id: request.id,
                    result: None,
                    error: Some(McpError {
                        code: -32601,
                        message: "Method not found".to_string(),
                    }),
                })
            }
        }
    }

    /// 执行工具
    async fn execute_tool(&self, tool_name: &str, arguments: &serde_json::Map<String, serde_json::Value>) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        match tool_name {
            "create_wallet" => {
                let wallet_type = arguments.get("wallet_type")
                    .and_then(|v| v.as_str())
                    .ok_or("Missing wallet_type")?;
                
                let name = arguments.get("name")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let wallet_info = match wallet_type {
                    "generate" => {
                        self.wallet_manager.generate_wallet(name).await?
                    }
                    "private_key" => {
                        let private_key_str = arguments.get("private_key")
                            .and_then(|v| v.as_str())
                            .ok_or("Missing private_key")?;
                        self.wallet_manager.create_from_hex(private_key_str, name).await?
                    }
                    "mnemonic" => {
                        let mnemonic = arguments.get("mnemonic")
                            .and_then(|v| v.as_str())
                            .ok_or("Missing mnemonic")?;
                        let passphrase = arguments.get("passphrase")
                            .and_then(|v| v.as_str());
                        let derivation_path = arguments.get("derivation_path")
                            .and_then(|v| v.as_str());
                        let index = arguments.get("index")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;
                        self.wallet_manager.create_from_mnemonic(
                            mnemonic,
                            passphrase,
                            derivation_path,
                            index,
                            name,
                        ).await?
                    }
                    _ => return Err("Invalid wallet_type".into()),
                };

                Ok(serde_json::to_string_pretty(&wallet_info)?)
            }
            "list_wallets" => {
                let wallets = self.wallet_manager.get_all_wallet_info().await;
                Ok(serde_json::to_string_pretty(&wallets)?)
            }
            "get_wallet" => {
                let address_str = arguments.get("address")
                    .and_then(|v| v.as_str())
                    .ok_or("Missing address")?;
                
                let address = Address::from_str(address_str)
                    .map_err(|_| "Invalid address format")?;
                
                match self.wallet_manager.get_wallet_info(address).await {
                    Some(info) => Ok(serde_json::to_string_pretty(&info)?),
                    None => Err("Wallet not found".into()),
                }
            }
            "delete_wallet" => {
                let address_str = arguments.get("address")
                    .and_then(|v| v.as_str())
                    .ok_or("Missing address")?;
                
                let address = Address::from_str(address_str)
                    .map_err(|_| "Invalid address format")?;
                
                self.wallet_manager.remove_wallet(address).await?;
                Ok("Wallet deleted successfully".to_string())
            }
            "sign_message" => {
                let address_str = arguments.get("address")
                    .and_then(|v| v.as_str())
                    .ok_or("Missing address")?;
                
                let message = arguments.get("message")
                    .and_then(|v| v.as_str())
                    .ok_or("Missing message")?;
                
                let address = Address::from_str(address_str)
                    .map_err(|_| "Invalid address format")?;
                
                match self.wallet_manager.get_signer(address).await {
                    Some(signer) => {
                        let signature = signer.sign_message(message.as_bytes())?;
                        let result = serde_json::json!({
                            "signature": format!("0x{}", hex::encode(&signature)),
                            "address": address,
                            "message": message
                        });
                        Ok(serde_json::to_string_pretty(&result)?)
                    }
                    None => Err("Wallet not found".into()),
                }
            }
            "deploy_erc20" => {
                if let Some(ref erc20_manager) = self.erc20_manager {
                    let erc20_manager = erc20_manager.lock().await;
                    let name = arguments.get("name")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing name")?;
                    
                    let symbol = arguments.get("symbol")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing symbol")?;
                    
                    let initial_supply_str = arguments.get("initial_supply")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing initial_supply")?;
                    
                    let initial_supply = alloy::primitives::U256::from_str(initial_supply_str)
                        .map_err(|_| "Invalid initial_supply format")?;
                    
                    let address = erc20_manager.deploy_contract(
                        name.to_string(),
                        symbol.to_string(),
                        initial_supply,
                    ).await?;
                    
                    let result = serde_json::json!({
                        "contract_address": format!("{:?}", address),
                        "name": name,
                        "symbol": symbol,
                        "initial_supply": initial_supply.to_string()
                    });
                    Ok(serde_json::to_string_pretty(&result)?)
                } else {
                    Err("ERC20 manager not initialized".into())
                }
            }
            "transfer_erc20" => {
                if let Some(ref erc20_manager) = self.erc20_manager {
                    let erc20_manager = erc20_manager.lock().await;
                    let contract_address_str = arguments.get("contract_address")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing contract_address")?;
                    
                    let to_str = arguments.get("to")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing to")?;
                    
                    let amount_str = arguments.get("amount")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing amount")?;
                    
                    let contract_address = alloy::primitives::Address::from_str(contract_address_str)
                        .map_err(|_| "Invalid contract_address format")?;
                    
                    let to = alloy::primitives::Address::from_str(to_str)
                        .map_err(|_| "Invalid to address format")?;
                    
                    let amount = alloy::primitives::U256::from_str(amount_str)
                        .map_err(|_| "Invalid amount format")?;
                    
                    let contract = erc20_manager.connect_to_contract(contract_address).await?;
                    let tx_hash = contract.transfer(TransferRequest {
                        to,
                        amount,
                    }).await?;
                    
                    let result = serde_json::json!({
                        "transaction_hash": format!("{:?}", tx_hash),
                        "contract_address": format!("{:?}", contract_address),
                        "to": format!("{:?}", to),
                        "amount": amount.to_string()
                    });
                    Ok(serde_json::to_string_pretty(&result)?)
                } else {
                    Err("ERC20 manager not initialized".into())
                }
            }
            "balance_erc20" => {
                eprintln!("DEBUG: Processing balance_erc20 request");
                if let Some(ref erc20_manager) = self.erc20_manager {
                    eprintln!("DEBUG: ERC20 manager found");
                    let erc20_manager = erc20_manager.lock().await;
                    let contract_address_str = arguments.get("contract_address")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing contract_address")?;
                    
                    let address_str = arguments.get("address")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing address")?;
                    
                    eprintln!("DEBUG: Contract address: {}, Query address: {}", contract_address_str, address_str);
                    
                    let contract_address = alloy::primitives::Address::from_str(contract_address_str)
                        .map_err(|_| "Invalid contract_address format")?;
                    
                    let address = alloy::primitives::Address::from_str(address_str)
                        .map_err(|_| "Invalid address format")?;
                    
                    eprintln!("DEBUG: Connecting to contract...");
                    let contract = erc20_manager.connect_to_contract(contract_address).await?;
                    eprintln!("DEBUG: Contract connected, querying balance...");
                    let balance = contract.balance_of(BalanceRequest { 
                        address
                    }).await?;
                    eprintln!("DEBUG: Balance query successful: {}", balance);
                    
                    let result = serde_json::json!({
                        "balance": balance.to_string(),
                        "contract_address": format!("{:?}", contract_address),
                        "address": format!("{:?}", address)
                    });
                    Ok(serde_json::to_string_pretty(&result)?)
                } else {
                    eprintln!("DEBUG: ERC20 manager not initialized");
                    Err("ERC20 manager not initialized".into())
                }
            }
            "get_uniswap_pair_info" => {
                info!("获取 Uniswap 交易对信息");
                if let Some(ref uniswap_manager) = self.uniswap_manager {
                    let uniswap_manager = uniswap_manager.lock().await;
                    
                    // 解析参数
                    let token_a_str = arguments.get("token_a")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing token_a")?;
                    
                    let token_b_str = arguments.get("token_b")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing token_b")?;
                    
                    let decimals_a = arguments.get("decimals_a")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(18) as u8;
                    
                    let decimals_b = arguments.get("decimals_b")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(18) as u8;
                    
                    info!("Token A: {}, Token B: {}", token_a_str, token_b_str);
                    
                    let token_a = alloy::primitives::Address::from_str(token_a_str)
                        .map_err(|_| "Invalid token_a address format")?;
                    
                    let token_b = alloy::primitives::Address::from_str(token_b_str)
                        .map_err(|_| "Invalid token_b address format")?;
                    
                    // 查询交易对信息
                    match uniswap_manager.get_pair_info(token_a, token_b).await {
                        Ok(Some(pair_info)) => {
                            info!("找到交易对: {:?}", pair_info.pair_address);
                            
                            // 判断代币顺序
                            let (reserve_a, reserve_b, decimals_a_actual, decimals_b_actual) = 
                                if pair_info.token_a == token_a {
                                    (pair_info.reserve_a, pair_info.reserve_b, decimals_a, decimals_b)
                                } else {
                                    (pair_info.reserve_b, pair_info.reserve_a, decimals_b, decimals_a)
                                };
                            
                            // 转换为人类可读格式
                            let divisor_a = alloy::primitives::U256::from(10u64).pow(alloy::primitives::U256::from(decimals_a_actual));
                            let divisor_b = alloy::primitives::U256::from(10u64).pow(alloy::primitives::U256::from(decimals_b_actual));
                            
                            let reserve_a_readable = if reserve_a >= divisor_a {
                                reserve_a / divisor_a
                            } else {
                                alloy::primitives::U256::ZERO
                            };
                            
                            let reserve_b_readable = if reserve_b >= divisor_b {
                                reserve_b / divisor_b
                            } else {
                                alloy::primitives::U256::ZERO
                            };
                            
                            // 计算价格
                            let price_a_to_b = if reserve_a_readable > alloy::primitives::U256::ZERO {
                                reserve_b_readable.saturating_mul(alloy::primitives::U256::from(10000u64)) / reserve_a_readable
                            } else {
                                alloy::primitives::U256::ZERO
                            };
                            
                            let price_b_to_a = if reserve_b_readable > alloy::primitives::U256::ZERO {
                                reserve_a_readable.saturating_mul(alloy::primitives::U256::from(10000u64)) / reserve_b_readable
                            } else {
                                alloy::primitives::U256::ZERO
                            };
                            
                            let result = serde_json::json!({
                                "pair_address": format!("{:?}", pair_info.pair_address),
                                "token_a": format!("{:?}", token_a),
                                "token_b": format!("{:?}", token_b),
                                "reserves": {
                                    "token_a": {
                                        "raw": reserve_a.to_string(),
                                        "readable": reserve_a_readable.to_string(),
                                        "decimals": decimals_a_actual
                                    },
                                    "token_b": {
                                        "raw": reserve_b.to_string(),
                                        "readable": reserve_b_readable.to_string(),
                                        "decimals": decimals_b_actual
                                    }
                                },
                                "prices": {
                                    "token_a_to_token_b": format!("{:.4}", price_a_to_b.as_limbs()[0] as f64 / 10000.0),
                                    "token_b_to_token_a": format!("{:.4}", price_b_to_a.as_limbs()[0] as f64 / 10000.0)
                                }
                            });
                            
                            Ok(serde_json::to_string_pretty(&result)?)
                        }
                        Ok(None) => {
                            Err("交易对不存在".into())
                        }
                        Err(e) => {
                            error!("查询交易对信息失败: {}", e);
                            Err(format!("查询失败: {}", e).into())
                        }
                    }
                } else {
                    Err("Uniswap manager not initialized".into())
                }
            }
            "uniswap_add_liquidity" => {
                info!("添加 Uniswap 流动性");
                if let Some(ref uniswap_manager) = self.uniswap_manager {
                    let uniswap_manager = uniswap_manager.lock().await;
                    
                    // 解析参数
                    let token_a_str = arguments.get("token_a")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing token_a")?;
                    
                    let token_b_str = arguments.get("token_b")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing token_b")?;
                    
                    let amount_a_str = arguments.get("amount_a")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing amount_a")?;
                    
                    let amount_b_str = arguments.get("amount_b")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing amount_b")?;
                    
                    let slippage_percent = arguments.get("slippage_percent")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(1) as u8;
                    
                    info!("Token A: {}, Token B: {}, Amount A: {}, Amount B: {}", 
                        token_a_str, token_b_str, amount_a_str, amount_b_str);
                    
                    let token_a = alloy::primitives::Address::from_str(token_a_str)
                        .map_err(|_| "Invalid token_a address format")?;
                    
                    let token_b = alloy::primitives::Address::from_str(token_b_str)
                        .map_err(|_| "Invalid token_b address format")?;
                    
                    let amount_a = alloy::primitives::U256::from_str(amount_a_str)
                        .map_err(|_| "Invalid amount_a format")?;
                    
                    let amount_b = alloy::primitives::U256::from_str(amount_b_str)
                        .map_err(|_| "Invalid amount_b format")?;
                    
                    // 添加流动性
                    match uniswap_manager.add_liquidity(token_a, token_b, amount_a, amount_b, slippage_percent).await {
                        Ok(tx_hash) => {
                            info!("添加流动性成功，交易哈希: {:?}", tx_hash);
                            
                            // 等待交易确认
                            tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
                            
                            // 查询添加流动性后的池子信息
                            let pair_info_result = uniswap_manager.get_pair_info(token_a, token_b).await;
                            
                            let mut result = serde_json::json!({
                                "transaction_hash": format!("{:?}", tx_hash),
                                "token_a": format!("{:?}", token_a),
                                "token_b": format!("{:?}", token_b),
                                "amount_a": amount_a.to_string(),
                                "amount_b": amount_b.to_string(),
                                "slippage_percent": slippage_percent,
                                "status": "success"
                            });
                            
                            // 添加池子信息
                            if let Ok(Some(pair_info)) = pair_info_result {
                                let (reserve_a, reserve_b) = if pair_info.token_a == token_a {
                                    (pair_info.reserve_a, pair_info.reserve_b)
                                } else {
                                    (pair_info.reserve_b, pair_info.reserve_a)
                                };
                                
                                result["pair_info"] = serde_json::json!({
                                    "pair_address": format!("{:?}", pair_info.pair_address),
                                    "reserve_a": reserve_a.to_string(),
                                    "reserve_b": reserve_b.to_string()
                                });
                            }
                            
                            Ok(serde_json::to_string_pretty(&result)?)
                        }
                        Err(e) => {
                            error!("添加流动性失败: {}", e);
                            Err(format!("添加流动性失败: {}", e).into())
                        }
                    }
                } else {
                    Err("Uniswap manager not initialized".into())
                }
            }
            "uniswap_swap_tokens" => {
                info!("执行 Uniswap 代币兑换");
                if let Some(ref uniswap_manager) = self.uniswap_manager {
                    let uniswap_manager = uniswap_manager.lock().await;
                    
                    // 解析参数
                    let token_in_str = arguments.get("token_in")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing token_in")?;
                    
                    let token_out_str = arguments.get("token_out")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing token_out")?;
                    
                    let amount_in_str = arguments.get("amount_in")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing amount_in")?;
                    
                    let slippage_percent = arguments.get("slippage_percent")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(5) as u8;
                    
                    info!("Token In: {}, Token Out: {}, Amount: {}", 
                        token_in_str, token_out_str, amount_in_str);
                    
                    let token_in = alloy::primitives::Address::from_str(token_in_str)
                        .map_err(|_| "Invalid token_in address format")?;
                    
                    let token_out = alloy::primitives::Address::from_str(token_out_str)
                        .map_err(|_| "Invalid token_out address format")?;
                    
                    let amount_in = alloy::primitives::U256::from_str(amount_in_str)
                        .map_err(|_| "Invalid amount_in format")?;
                    
                    // 执行实际交易
                    match uniswap_manager.swap_tokens(token_in, token_out, amount_in, slippage_percent).await {
                        Ok(tx_hash) => {
                            info!("兑换成功，交易哈希: {:?}", tx_hash);
                            
                            // 等待交易确认
                            tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
                            
                            // 查询兑换后的池子信息
                            let pair_info_result = uniswap_manager.get_pair_info(token_in, token_out).await;
                            
                            let mut result = serde_json::json!({
                                "transaction_hash": format!("{:?}", tx_hash),
                                "token_in": format!("{:?}", token_in),
                                "token_out": format!("{:?}", token_out),
                                "amount_in": amount_in.to_string(),
                                "slippage_percent": slippage_percent,
                                "status": "success"
                            });
                            
                            // 添加池子信息
                            if let Ok(Some(pair_info)) = pair_info_result {
                                let (reserve_in, reserve_out) = if pair_info.token_a == token_in {
                                    (pair_info.reserve_a, pair_info.reserve_b)
                                } else {
                                    (pair_info.reserve_b, pair_info.reserve_a)
                                };
                                
                                result["pair_info"] = serde_json::json!({
                                    "pair_address": format!("{:?}", pair_info.pair_address),
                                    "reserve_in": reserve_in.to_string(),
                                    "reserve_out": reserve_out.to_string()
                                });
                            }
                            
                            Ok(serde_json::to_string_pretty(&result)?)
                        }
                        Err(e) => {
                            error!("兑换失败: {}", e);
                            Err(format!("兑换失败: {}", e).into())
                        }
                    }
                } else {
                    Err("Uniswap manager not initialized".into())
                }
            }
            "get_balance" => {
                info!("查询余额");
                
                // 解析地址参数
                let address_str = arguments.get("address")
                    .and_then(|v| v.as_str())
                    .ok_or("Missing address")?;
                
                let address = alloy::primitives::Address::from_str(address_str)
                    .map_err(|_| "Invalid address format")?;
                
                // 检查是否提供了代币地址
                if let Some(token_address_str) = arguments.get("token_address").and_then(|v| v.as_str()) {
                    // 查询 ERC20 代币余额
                    if let Some(ref erc20_manager) = self.erc20_manager {
                        let erc20_manager = erc20_manager.lock().await;
                        let token_address = alloy::primitives::Address::from_str(token_address_str)
                            .map_err(|_| "Invalid token_address format")?;
                        
                        let contract = erc20_manager.connect_to_contract(token_address).await?;
                        let balance = contract.balance_of(crate::erc20::BalanceRequest { address }).await?;
                        
                        let result = serde_json::json!({
                            "balance": balance.to_string(),
                            "balance_formatted": format_balance(balance, 18),
                            "address": format!("{:?}", address),
                            "token_address": format!("{:?}", token_address),
                            "decimals": 18,
                            "symbol": "ERC20"
                        });
                        Ok(serde_json::to_string_pretty(&result)?)
                    } else {
                        Err("ERC20 manager not initialized".into())
                    }
                } else {
                    // 查询 ETH 余额
                    if let Some(ref erc20_manager) = self.erc20_manager {
                        let erc20_manager = erc20_manager.lock().await;
                        let balance = erc20_manager.get_eth_balance(address).await?;
                        
                        let result = serde_json::json!({
                            "balance": balance.to_string(),
                            "balance_formatted": format_balance(balance, 18),
                            "address": format!("{:?}", address),
                            "decimals": 18,
                            "symbol": "ETH"
                        });
                        Ok(serde_json::to_string_pretty(&result)?)
                    } else {
                        Err("ERC20 manager not initialized".into())
                    }
                }
            }
            "get_token_price" => {
                info!("查询代币价格");
                if let Some(ref uniswap_manager) = self.uniswap_manager {
                    let uniswap_manager = uniswap_manager.lock().await;
                    
                    // 解析参数
                    let token_address_str = arguments.get("token_address")
                        .and_then(|v| v.as_str())
                        .ok_or("Missing token_address")?;
                    
                    let quote_token_str = arguments.get("quote_token")
                        .and_then(|v| v.as_str())
                        .unwrap_or(crate::uniswapv2::WETH_ADDRESS);
                    
                    let decimals_token = arguments.get("decimals_token")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(18) as u8;
                    
                    let decimals_quote = arguments.get("decimals_quote")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(18) as u8;
                    
                    info!("Token: {}, Quote: {}", token_address_str, quote_token_str);
                    
                    let token_address = alloy::primitives::Address::from_str(token_address_str)
                        .map_err(|_| "Invalid token_address format")?;
                    
                    let quote_token = alloy::primitives::Address::from_str(quote_token_str)
                        .map_err(|_| "Invalid quote_token format")?;
                    
                    // 获取交易对信息
                    match uniswap_manager.get_pair_info(token_address, quote_token).await {
                        Ok(Some(pair_info)) => {
                            info!("找到交易对: {:?}", pair_info.pair_address);
                            
                            // 判断代币顺序并计算价格
                            let (reserve_token, reserve_quote) = if pair_info.token_a == token_address {
                                (pair_info.reserve_a, pair_info.reserve_b)
                            } else {
                                (pair_info.reserve_b, pair_info.reserve_a)
                            };
                            
                            // 计算价格: price = reserve_quote / reserve_token
                            // 需要考虑精度差异
                            let price = if reserve_token > alloy::primitives::U256::ZERO {
                                // 为了保持精度，先乘以 10^18，然后再除
                                let price_scaled = reserve_quote
                                    .saturating_mul(alloy::primitives::U256::from(10u128.pow(18)))
                                    / reserve_token;
                                price_scaled
                            } else {
                                alloy::primitives::U256::ZERO
                            };
                            
                            // 格式化价格（转换为人类可读格式）
                            let price_readable = format_balance(price, 18);
                            
                            let result = serde_json::json!({
                                "token_address": format!("{:?}", token_address),
                                "quote_token": format!("{:?}", quote_token),
                                "price": price.to_string(),
                                "price_formatted": price_readable,
                                "pair_address": format!("{:?}", pair_info.pair_address),
                                "liquidity": {
                                    "reserve_token": reserve_token.to_string(),
                                    "reserve_quote": reserve_quote.to_string(),
                                    "reserve_token_formatted": format_balance(reserve_token, decimals_token),
                                    "reserve_quote_formatted": format_balance(reserve_quote, decimals_quote)
                                }
                            });
                            
                            Ok(serde_json::to_string_pretty(&result)?)
                        }
                        Ok(None) => {
                            Err("交易对不存在".into())
                        }
                        Err(e) => {
                            error!("查询代币价格失败: {}", e);
                            Err(format!("查询失败: {}", e).into())
                        }
                    }
                } else {
                    Err("Uniswap manager not initialized".into())
                }
            }
            _ => Err("Unknown tool".into()),
        }
    }
}

/// 格式化余额为人类可读格式
/// 
/// 将带精度的余额转换为小数形式
fn format_balance(balance: alloy::primitives::U256, decimals: u8) -> String {
    let divisor = alloy::primitives::U256::from(10u128.pow(decimals as u32));
    let integer_part = balance / divisor;
    let remainder = balance % divisor;
    
    if remainder == alloy::primitives::U256::ZERO {
        format!("{}", integer_part)
    } else {
        // 格式化小数部分
        let remainder_str = format!("{:0width$}", remainder, width = decimals as usize);
        let trimmed = remainder_str.trim_end_matches('0');
        format!("{}.{}", integer_part, trimmed)
    }
}

/// 启动 MCP 服务器
pub async fn start_mcp_server(
    wallet_manager: Arc<BasicWalletManager>,
    port: u16,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mcp_server = WalletMcpServer::new(wallet_manager);
    start_mcp_server_with_instance(mcp_server, port).await
}

/// 使用指定实例启动 MCP 服务器
pub async fn start_mcp_server_with_instance(
    mcp_server: WalletMcpServer,
    port: u16,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // 创建 TCP 监听器
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port)).await?;
    info!("MCP server starting on port {}", port);

    loop {
        let (stream, _) = listener.accept().await?;
        let server = mcp_server.clone();
        
        tokio::spawn(async move {
            if let Err(e) = handle_connection(stream, server).await {
                error!("Error handling connection: {}", e);
            }
        });
    }
}

/// 处理单个连接
async fn handle_connection(
    mut stream: tokio::net::TcpStream,
    server: WalletMcpServer,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    
    let (reader, mut writer) = stream.split();
    let mut reader = BufReader::new(reader);
    let mut line = String::new();
    
    while reader.read_line(&mut line).await? > 0 {
        let request: McpRequest = serde_json::from_str(&line.trim())?;
        let response = match server.handle_request(request).await {
            Ok(response) => response,
            Err(e) => {
                eprintln!("DEBUG: Error handling request: {}", e);
                McpResponse {
                    jsonrpc: "2.0".to_string(),
                    id: 0,
                    result: None,
                    error: Some(McpError {
                        code: -32603,
                        message: format!("Internal error: {}", e),
                    }),
                }
            }
        };
        let response_json = serde_json::to_string(&response)?;
        
        writer.write_all(response_json.as_bytes()).await?;
        writer.write_all(b"\n").await?;
        writer.flush().await?;
        
        line.clear();
    }
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::basic_wallet::BasicWalletManager;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_create_wallet_tool() {
        let temp_dir = TempDir::new().unwrap();
        let wallet_manager = Arc::new(BasicWalletManager::new(temp_dir.path().to_path_buf()));
        let mcp_server = WalletMcpServer::new(wallet_manager);

        let arguments = serde_json::json!({
            "wallet_type": "generate",
            "name": "test_wallet"
        });

        let result = mcp_server.execute_tool("create_wallet", arguments.as_object().unwrap()).await;
        assert!(result.is_ok());
        
        let wallet_info_str = result.unwrap();
        assert!(wallet_info_str.contains("test_wallet"));
        assert!(wallet_info_str.contains("PrivateKey"));
    }

    #[tokio::test]
    async fn test_list_wallets_tool() {
        let temp_dir = TempDir::new().unwrap();
        let wallet_manager = Arc::new(BasicWalletManager::new(temp_dir.path().to_path_buf()));
        let mcp_server = WalletMcpServer::new(wallet_manager);

        // 先创建一个钱包
        let arguments = serde_json::json!({
            "wallet_type": "generate",
            "name": "test_wallet"
        });
        mcp_server.execute_tool("create_wallet", arguments.as_object().unwrap()).await.unwrap();

        // 测试列出钱包
        let result = mcp_server.execute_tool("list_wallets", &serde_json::Map::new()).await;
        assert!(result.is_ok());
        let wallets_str = result.unwrap();
        assert!(wallets_str.contains("test_wallet"));
    }

    #[test]
    fn test_format_balance() {
        // 测试整数余额
        let balance = alloy::primitives::U256::from(1000000000000000000u128); // 1 ETH
        let formatted = format_balance(balance, 18);
        assert_eq!(formatted, "1");

        // 测试带小数的余额
        let balance = alloy::primitives::U256::from(1500000000000000000u128); // 1.5 ETH
        let formatted = format_balance(balance, 18);
        assert_eq!(formatted, "1.5");

        // 测试小数点后多位
        let balance = alloy::primitives::U256::from(1234567890000000000u128); // 1.23456789 ETH
        let formatted = format_balance(balance, 18);
        assert_eq!(formatted, "1.23456789");

        // 测试零值
        let balance = alloy::primitives::U256::ZERO;
        let formatted = format_balance(balance, 18);
        assert_eq!(formatted, "0");
    }

    #[test]
    fn test_tool_count() {
        // 确保工具总数正确
        let tools = WalletMcpServer::get_tools();
        assert_eq!(tools.len(), 13, "应该有 13 个 MCP 工具");
        
        // 验证新工具存在
        let tool_names: Vec<String> = tools.iter().map(|t| t.name.clone()).collect();
        assert!(tool_names.contains(&"get_balance".to_string()), "应该包含 get_balance 工具");
        assert!(tool_names.contains(&"get_token_price".to_string()), "应该包含 get_token_price 工具");
    }
}
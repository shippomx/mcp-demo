//! 基础钱包管理模块
//! 
//! 使用基础加密库实现简单的钱包功能

use ethereum_types::{Address, H256};
use k256::ecdsa::SigningKey;
// use k256::elliptic_curve::sec1::ToEncodedPoint; // 暂时未使用
use k256::ecdsa::signature::hazmat::PrehashSigner;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use eyre::Result;
use chrono::{DateTime, Utc};
use rand::Rng;

/// 钱包信息结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WalletInfo {
    pub address: Address,
    pub name: Option<String>,
    pub wallet_type: WalletType,
    pub created_at: DateTime<Utc>,
}

/// 钱包类型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum WalletType {
    PrivateKey,
    Mnemonic,
    Keystore,
    Ledger,
    Trezor,
    Aws,
    Gcp,
}

/// 基础钱包签名器
#[derive(Debug, Clone)]
pub struct BasicWalletSigner {
    pub private_key: H256,
    pub address: Address,
    pub wallet_type: WalletType,
    pub mnemonic: Option<String>,
}

impl BasicWalletSigner {
    /// 从私钥创建签名器
    pub fn from_private_key(private_key: H256) -> Result<Self> {
        let address = Self::private_key_to_address(&private_key)?;
        Ok(Self {
            private_key,
            address,
            wallet_type: WalletType::PrivateKey,
            mnemonic: None,
        })
    }

    /// 生成随机私钥
    pub fn generate() -> Result<Self> {
        let mut rng = rand::thread_rng();
        let mut private_key_bytes = [0u8; 32];
        rng.fill(&mut private_key_bytes);
        let private_key = H256::from_slice(&private_key_bytes);
        Self::from_private_key(private_key)
    }

    /// 从助记词创建签名器（简化实现）
    pub fn from_mnemonic(
        mnemonic: &str,
        _passphrase: Option<&str>,
        _derivation_path: Option<&str>,
        _index: u32,
    ) -> Result<Self> {
        // 简化实现：从助记词生成确定性私钥
        // 在实际应用中，这里应该使用BIP39和BIP44标准
        let mnemonic_hash = keccak256(mnemonic.as_bytes());
        let private_key = H256::from_slice(&mnemonic_hash);
        let address = Self::private_key_to_address(&private_key)?;
        
        Ok(Self {
            private_key,
            address,
            wallet_type: WalletType::Mnemonic,
            mnemonic: Some(mnemonic.to_string()),
        })
    }

    /// 从十六进制字符串创建签名器
    pub fn from_hex(hex_str: &str) -> Result<Self> {
        let hex_str = hex_str.trim_start_matches("0x");
        let bytes = hex::decode(hex_str)
            .map_err(|e| eyre::eyre!("Invalid hex string: {}", e))?;
        
        if bytes.len() != 32 {
            return Err(eyre::eyre!("Private key must be 32 bytes"));
        }

        let mut private_key_bytes = [0u8; 32];
        private_key_bytes.copy_from_slice(&bytes);
        let private_key = H256::from_slice(&private_key_bytes);
        Self::from_private_key(private_key)
    }

    /// 从私钥计算地址
    fn private_key_to_address(private_key: &H256) -> Result<Address> {
        let private_key_bytes: [u8; 32] = private_key.as_bytes().try_into()
            .map_err(|_| eyre::eyre!("Invalid private key length"))?;
        let signing_key = SigningKey::from_bytes(&private_key_bytes.into())
            .map_err(|e| eyre::eyre!("Invalid private key: {}", e))?;
        
        let verifying_key = signing_key.verifying_key();
        let public_key = verifying_key.to_encoded_point(false);
        let public_key_bytes = public_key.as_bytes();
        
        // 去掉第一个字节（0x04），取后64字节
        let uncompressed = &public_key_bytes[1..];
        
        // 计算 Keccak256 哈希
        let hash = keccak256(uncompressed);
        
        // 取后20字节作为地址
        let mut address_bytes = [0u8; 20];
        address_bytes.copy_from_slice(&hash[12..]);
        
        Ok(Address::from_slice(&address_bytes))
    }

    /// 签名消息
    pub fn sign_message(&self, message: &[u8]) -> Result<Vec<u8>> {
        // 添加以太坊消息前缀
        let prefix = b"\x19Ethereum Signed Message:\n";
        let message_len = message.len().to_string();
        let mut prefixed_message = Vec::new();
        prefixed_message.extend_from_slice(prefix);
        prefixed_message.extend_from_slice(message_len.as_bytes());
        prefixed_message.extend_from_slice(message);

        // 计算哈希
        let hash = keccak256(&prefixed_message);
        let hash_bytes = H256::from_slice(&hash);

        self.sign_hash(&hash_bytes)
    }

    /// 签名哈希
    pub fn sign_hash(&self, hash: &H256) -> Result<Vec<u8>> {
        let private_key_bytes: [u8; 32] = self.private_key.as_bytes().try_into()
            .map_err(|_| eyre::eyre!("Invalid private key length"))?;
        let signing_key = SigningKey::from_bytes(&private_key_bytes.into())
            .map_err(|e| eyre::eyre!("Invalid private key: {}", e))?;

        let signature: k256::ecdsa::Signature = signing_key.sign_prehash(hash.as_bytes())
            .map_err(|e| eyre::eyre!("Signing failed: {}", e))?;

        // 转换为以太坊格式 (r, s, v)
        let (r, s) = signature.split_bytes();
        let v = 27; // 或者 28，取决于恢复ID

        let mut signature_bytes = Vec::new();
        signature_bytes.extend_from_slice(&r);
        signature_bytes.extend_from_slice(&s);
        signature_bytes.push(v);

        Ok(signature_bytes)
    }

    /// 获取地址
    pub fn address(&self) -> Address {
        self.address
    }
}

/// 基础钱包管理器
#[derive(Debug)]
pub struct BasicWalletManager {
    /// 钱包存储路径
    storage_path: PathBuf,
    /// 内存中的钱包映射
    wallets: Arc<RwLock<HashMap<Address, BasicWalletSigner>>>,
    /// 钱包信息映射
    wallet_info: Arc<RwLock<HashMap<Address, WalletInfo>>>,
}

impl BasicWalletManager {
    /// 创建新的钱包管理器
    pub fn new(storage_path: PathBuf) -> Self {
        Self {
            storage_path,
            wallets: Arc::new(RwLock::new(HashMap::new())),
            wallet_info: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// 从私钥创建钱包（暂时未使用，保留用于未来扩展）
    #[allow(dead_code)]
    pub async fn create_from_private_key(
        &self,
        private_key: H256,
        name: Option<String>,
    ) -> Result<WalletInfo> {
        let signer = BasicWalletSigner::from_private_key(private_key)?;
        let address = signer.address();
        
        let wallet_info = WalletInfo {
            address,
            name,
            wallet_type: WalletType::PrivateKey,
            created_at: Utc::now(),
        };

        // 存储到内存
        {
            let mut wallets = self.wallets.write().await;
            wallets.insert(address, signer);
        }

        {
            let mut wallet_info_map = self.wallet_info.write().await;
            wallet_info_map.insert(address, wallet_info.clone());
        }

        // 保存到文件
        self.save_wallet_info(&wallet_info).await?;

        Ok(wallet_info)
    }

    /// 生成新钱包
    pub async fn generate_wallet(&self, name: Option<String>) -> Result<WalletInfo> {
        let signer = BasicWalletSigner::generate()?;
        let address = signer.address();
        
        let wallet_info = WalletInfo {
            address,
            name,
            wallet_type: WalletType::PrivateKey,
            created_at: Utc::now(),
        };

        // 存储到内存
        {
            let mut wallets = self.wallets.write().await;
            wallets.insert(address, signer);
        }

        {
            let mut wallet_info_map = self.wallet_info.write().await;
            wallet_info_map.insert(address, wallet_info.clone());
        }

        // 保存到文件
        self.save_wallet_info(&wallet_info).await?;

        Ok(wallet_info)
    }

    /// 从十六进制字符串创建钱包
    pub async fn create_from_hex(
        &self,
        hex_str: &str,
        name: Option<String>,
    ) -> Result<WalletInfo> {
        let signer = BasicWalletSigner::from_hex(hex_str)?;
        let address = signer.address();
        
        let wallet_info = WalletInfo {
            address,
            name,
            wallet_type: signer.wallet_type.clone(),
            created_at: Utc::now(),
        };

        // 存储到内存
        {
            let mut wallets = self.wallets.write().await;
            wallets.insert(address, signer);
        }

        {
            let mut wallet_info_map = self.wallet_info.write().await;
            wallet_info_map.insert(address, wallet_info.clone());
        }

        // 保存到文件
        self.save_wallet_info(&wallet_info).await?;

        Ok(wallet_info)
    }

    /// 从助记词创建钱包
    pub async fn create_from_mnemonic(
        &self,
        mnemonic: &str,
        passphrase: Option<&str>,
        derivation_path: Option<&str>,
        index: u32,
        name: Option<String>,
    ) -> Result<WalletInfo> {
        let signer = BasicWalletSigner::from_mnemonic(
            mnemonic,
            passphrase,
            derivation_path,
            index,
        )?;
        let address = signer.address();
        
        let wallet_info = WalletInfo {
            address,
            name,
            wallet_type: signer.wallet_type.clone(),
            created_at: Utc::now(),
        };

        // 存储到内存
        {
            let mut wallets = self.wallets.write().await;
            wallets.insert(address, signer);
        }

        {
            let mut wallet_info_map = self.wallet_info.write().await;
            wallet_info_map.insert(address, wallet_info.clone());
        }

        // 保存到文件
        self.save_wallet_info(&wallet_info).await?;

        Ok(wallet_info)
    }

    /// 获取钱包签名器
    pub async fn get_signer(&self, address: Address) -> Option<BasicWalletSigner> {
        let wallets = self.wallets.read().await;
        wallets.get(&address).cloned()
    }

    /// 获取所有钱包信息
    pub async fn get_all_wallets(&self) -> Vec<WalletInfo> {
        let wallet_info_map = self.wallet_info.read().await;
        wallet_info_map.values().cloned().collect()
    }

    /// 获取钱包信息
    pub async fn get_wallet_info(&self, address: Address) -> Option<WalletInfo> {
        let wallet_info_map = self.wallet_info.read().await;
        wallet_info_map.get(&address).cloned()
    }

    /// 删除钱包
    pub async fn remove_wallet(&self, address: Address) -> Result<()> {
        // 从内存中移除
        {
            let mut wallets = self.wallets.write().await;
            wallets.remove(&address);
        }

        {
            let mut wallet_info_map = self.wallet_info.write().await;
            wallet_info_map.remove(&address);
        }

        // 从文件中删除
        self.delete_wallet_file(address).await?;

        Ok(())
    }

    /// 保存钱包信息到文件
    async fn save_wallet_info(&self, wallet_info: &WalletInfo) -> Result<()> {
        let wallet_file = self.storage_path.join(format!("{}.json", wallet_info.address));
        let content = serde_json::to_string_pretty(wallet_info)?;
        tokio::fs::write(wallet_file, content).await?;
        Ok(())
    }

    /// 从文件删除钱包信息
    async fn delete_wallet_file(&self, address: Address) -> Result<()> {
        let wallet_file = self.storage_path.join(format!("{}.json", address));
        if wallet_file.exists() {
            tokio::fs::remove_file(wallet_file).await?;
        }
        Ok(())
    }

    /// 从存储路径加载所有钱包
    pub async fn load_wallets_from_storage(&self) -> Result<()> {
        if !self.storage_path.exists() {
            tokio::fs::create_dir_all(&self.storage_path).await?;
            return Ok(());
        }

        let mut entries = tokio::fs::read_dir(&self.storage_path).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().map_or(false, |ext| ext == "json") {
                if let Some(file_name) = path.file_stem() {
                    if let Some(address_str) = file_name.to_str() {
                        if let Ok(address) = address_str.parse::<Address>() {
                            let content = tokio::fs::read_to_string(&path).await?;
                            if let Ok(wallet_info) = serde_json::from_str::<WalletInfo>(&content) {
                                let mut wallet_info_map = self.wallet_info.write().await;
                                wallet_info_map.insert(address, wallet_info);
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// 获取钱包数量
    pub async fn wallet_count(&self) -> usize {
        let wallets = self.wallets.read().await;
        wallets.len()
    }

    /// 获取所有钱包信息
    pub async fn get_all_wallet_info(&self) -> Vec<WalletInfo> {
        self.wallet_info.read().await.values().cloned().collect()
    }

    /// 检查钱包是否存在
    pub async fn has_wallet(&self, address: Address) -> bool {
        let wallets = self.wallets.read().await;
        wallets.contains_key(&address)
    }
}

/// Keccak256 哈希函数
fn keccak256(data: &[u8]) -> [u8; 32] {
    use sha3::{Digest, Keccak256};
    let mut hasher = Keccak256::new();
    hasher.update(data);
    let result = hasher.finalize();
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&result);
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_generate_wallet() {
        let temp_dir = TempDir::new().unwrap();
        let manager = BasicWalletManager::new(temp_dir.path().to_path_buf());
        
        let wallet_info = manager
            .generate_wallet(Some("test_wallet".to_string()))
            .await
            .unwrap();

        assert_eq!(wallet_info.name, Some("test_wallet".to_string()));
        assert_eq!(wallet_info.wallet_type, WalletType::PrivateKey);
        assert!(manager.has_wallet(wallet_info.address).await);
    }

    #[tokio::test]
    async fn test_create_wallet_from_hex() {
        let temp_dir = TempDir::new().unwrap();
        let manager = BasicWalletManager::new(temp_dir.path().to_path_buf());
        
        let private_key_hex = "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef";
        let wallet_info = manager
            .create_from_hex(private_key_hex, Some("hex_wallet".to_string()))
            .await
            .unwrap();

        assert_eq!(wallet_info.name, Some("hex_wallet".to_string()));
        assert_eq!(wallet_info.wallet_type, WalletType::PrivateKey);
        assert!(manager.has_wallet(wallet_info.address).await);
    }

    #[test]
    fn test_wallet_signer() {
        let signer = BasicWalletSigner::generate().unwrap();
        let address = signer.address();
        
        // 测试签名
        let message = b"Hello, Ethereum!";
        let signature = signer.sign_message(message).unwrap();
        
        assert_eq!(signature.len(), 65); // r(32) + s(32) + v(1)
        assert_eq!(signer.address(), address);
    }

    #[tokio::test]
    async fn test_create_wallet_from_mnemonic() {
        let temp_dir = TempDir::new().unwrap();
        let manager = BasicWalletManager::new(temp_dir.path().to_path_buf());
        
        let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let wallet_info = manager
            .create_from_mnemonic(mnemonic, None, None, 0, Some("mnemonic_wallet".to_string()))
            .await
            .unwrap();

        assert_eq!(wallet_info.name, Some("mnemonic_wallet".to_string()));
        assert_eq!(wallet_info.wallet_type, WalletType::Mnemonic);
        assert!(manager.has_wallet(wallet_info.address).await);
    }
}

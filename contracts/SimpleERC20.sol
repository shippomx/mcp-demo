// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/**
 * @title SimpleERC20
 * @dev 实现标准 ERC20 代币，包含 approve 和 mint 功能
 * @notice 这是一个带有铸币功能的 ERC20 代币合约
 */
contract SimpleERC20 {
    // 状态变量
    string public name;
    string public symbol;
    uint8 public decimals;
    uint256 public totalSupply;
    
    // 地址所有者
    address public owner;
    
    // 余额映射
    mapping(address => uint256) public balanceOf;
    
    // 授权映射：owner => spender => amount
    mapping(address => mapping(address => uint256)) public allowance;
    
    // 事件定义
    event Transfer(address indexed from, address indexed to, uint256 value);
    event Approval(address indexed owner, address indexed spender, uint256 value);
    event Mint(address indexed to, uint256 amount);
    event OwnershipTransferred(address indexed previousOwner, address indexed newOwner);
    
    // 修饰器：仅所有者可调用
    modifier onlyOwner() {
        require(msg.sender == owner, "SimpleERC20: caller is not the owner");
        _;
    }
    
    /**
     * @dev 构造函数
     * @param _name 代币名称
     * @param _symbol 代币符号
     * @param _decimals 小数位数
     * @param _initialSupply 初始供应量
     */
    constructor(
        string memory _name,
        string memory _symbol,
        uint8 _decimals,
        uint256 _initialSupply
    ) {
        name = _name;
        symbol = _symbol;
        decimals = _decimals;
        owner = msg.sender;
        
        // 如果有初始供应量，铸造给合约创建者
        if (_initialSupply > 0) {
            _mint(msg.sender, _initialSupply);
        }
    }
    
    /**
     * @dev 转账函数
     * @param _to 接收地址
     * @param _value 转账金额
     * @return success 是否成功
     */
    function transfer(address _to, uint256 _value) public returns (bool success) {
        require(_to != address(0), "SimpleERC20: transfer to the zero address");
        require(balanceOf[msg.sender] >= _value, "SimpleERC20: insufficient balance");
        
        balanceOf[msg.sender] -= _value;
        balanceOf[_to] += _value;
        
        emit Transfer(msg.sender, _to, _value);
        return true;
    }
    
    /**
     * @dev 授权函数 - 允许 spender 从调用者账户花费指定数量的代币
     * @param _spender 被授权地址
     * @param _value 授权金额
     * @return success 是否成功
     */
    function approve(address _spender, uint256 _value) public returns (bool success) {
        require(_spender != address(0), "SimpleERC20: approve to the zero address");
        
        allowance[msg.sender][_spender] = _value;
        
        emit Approval(msg.sender, _spender, _value);
        return true;
    }
    
    /**
     * @dev 从授权账户转账
     * @param _from 发送地址
     * @param _to 接收地址
     * @param _value 转账金额
     * @return success 是否成功
     */
    function transferFrom(
        address _from,
        address _to,
        uint256 _value
    ) public returns (bool success) {
        require(_from != address(0), "SimpleERC20: transfer from the zero address");
        require(_to != address(0), "SimpleERC20: transfer to the zero address");
        require(balanceOf[_from] >= _value, "SimpleERC20: insufficient balance");
        require(allowance[_from][msg.sender] >= _value, "SimpleERC20: insufficient allowance");
        
        balanceOf[_from] -= _value;
        balanceOf[_to] += _value;
        allowance[_from][msg.sender] -= _value;
        
        emit Transfer(_from, _to, _value);
        return true;
    }
    
    /**
     * @dev 铸币函数 - 只有所有者可以调用
     * @param _to 接收新铸造代币的地址
     * @param _amount 铸造数量
     * @return success 是否成功
     */
    function mint(address _to, uint256 _amount) public onlyOwner returns (bool success) {
        require(_to != address(0), "SimpleERC20: mint to the zero address");
        
        _mint(_to, _amount);
        return true;
    }
    
    /**
     * @dev 内部铸币函数
     * @param _to 接收地址
     * @param _amount 铸造数量
     */
    function _mint(address _to, uint256 _amount) internal {
        totalSupply += _amount;
        balanceOf[_to] += _amount;
        
        emit Mint(_to, _amount);
        emit Transfer(address(0), _to, _amount);
    }
    
    /**
     * @dev 转移所有权
     * @param _newOwner 新所有者地址
     */
    function transferOwnership(address _newOwner) public onlyOwner {
        require(_newOwner != address(0), "SimpleERC20: new owner is the zero address");
        
        address oldOwner = owner;
        owner = _newOwner;
        
        emit OwnershipTransferred(oldOwner, _newOwner);
    }
    
    /**
     * @dev 增加授权额度
     * @param _spender 被授权地址
     * @param _addedValue 增加的金额
     * @return success 是否成功
     */
    function increaseAllowance(address _spender, uint256 _addedValue) public returns (bool success) {
        require(_spender != address(0), "SimpleERC20: approve to the zero address");
        
        allowance[msg.sender][_spender] += _addedValue;
        
        emit Approval(msg.sender, _spender, allowance[msg.sender][_spender]);
        return true;
    }
    
    /**
     * @dev 减少授权额度
     * @param _spender 被授权地址
     * @param _subtractedValue 减少的金额
     * @return success 是否成功
     */
    function decreaseAllowance(address _spender, uint256 _subtractedValue) public returns (bool success) {
        require(_spender != address(0), "SimpleERC20: approve to the zero address");
        require(allowance[msg.sender][_spender] >= _subtractedValue, "SimpleERC20: decreased allowance below zero");
        
        allowance[msg.sender][_spender] -= _subtractedValue;
        
        emit Approval(msg.sender, _spender, allowance[msg.sender][_spender]);
        return true;
    }
}


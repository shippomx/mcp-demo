#!/usr/bin/env python3
"""
简单的 MCP 客户端用于测试
"""

import socket
import json
import sys

def mcp_call(host, port, method, params=None):
    """发送 MCP 请求并接收响应"""
    request_id = 1
    request = {
        "jsonrpc": "2.0",
        "id": request_id,
        "method": method,
        "params": params or {}
    }
    
    # 连接到 MCP server
    sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    sock.settimeout(60)  # 60秒超时
    
    try:
        sock.connect((host, port))
        
        # 发送请求
        request_json = json.dumps(request) + "\n"
        sock.sendall(request_json.encode('utf-8'))
        
        # 接收响应
        response_data = b""
        while True:
            chunk = sock.recv(4096)
            if not chunk:
                break
            response_data += chunk
            if b"\n" in response_data:
                break
        
        # 解析响应
        response_json = response_data.decode('utf-8').strip()
        if response_json:
            return json.loads(response_json)
        else:
            return {"error": "Empty response"}
            
    except socket.timeout:
        return {"error": "Request timeout"}
    except Exception as e:
        return {"error": str(e)}
    finally:
        sock.close()

if __name__ == "__main__":
    if len(sys.argv) < 2:
        print("Usage: mcp_test_client.py <command> [args...]")
        print("Commands:")
        print("  tools_list")
        print("  deploy_erc20 <name> <symbol> <initial_supply>")
        print("  balance_erc20 <contract_address> <address>")
        sys.exit(1)
    
    command = sys.argv[1]
    host = "localhost"
    port = 8081
    
    if command == "tools_list":
        response = mcp_call(host, port, "tools/list")
        print(json.dumps(response, indent=2))
    
    elif command == "deploy_erc20":
        if len(sys.argv) < 5:
            print("Error: deploy_erc20 requires name, symbol, and initial_supply")
            sys.exit(1)
        
        name = sys.argv[2]
        symbol = sys.argv[3]
        initial_supply = sys.argv[4]
        
        params = {
            "name": "deploy_erc20",
            "arguments": {
                "name": name,
                "symbol": symbol,
                "initial_supply": initial_supply
            }
        }
        
        response = mcp_call(host, port, "tools/call", params)
        print(json.dumps(response, indent=2))
    
    elif command == "balance_erc20":
        if len(sys.argv) < 4:
            print("Error: balance_erc20 requires contract_address and address")
            sys.exit(1)
        
        contract_address = sys.argv[2]
        address = sys.argv[3]
        
        params = {
            "name": "balance_erc20",
            "arguments": {
                "contract_address": contract_address,
                "address": address
            }
        }
        
        response = mcp_call(host, port, "tools/call", params)
        print(json.dumps(response, indent=2))
    
    else:
        print(f"Unknown command: {command}")
        sys.exit(1)


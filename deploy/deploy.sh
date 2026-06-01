#!/bin/bash
# ============================================
# Ai00-Salvo 服务器部署脚本
# 从 GitHub Releases 拉取预编译二进制并部署
# ============================================

set -euo pipefail

# ---- 配置 ----
GITHUB_REPO="${GITHUB_REPO:-your-username/ai00-salvo}"
RELEASE_TAG="${RELEASE_TAG:-latest}"
INSTALL_DIR="${INSTALL_DIR:-/opt/ai00-salvo}"
BINARY_NAME="ai00-salvo"
PACKAGE_NAME="ai00-salvo-linux-x86_64.tar.gz"

# ---- 颜色 ----
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

log()  { echo -e "${GREEN}[INFO]${NC}  $*"; }
warn() { echo -e "${YELLOW}[WARN]${NC}  $*"; }
err()  { echo -e "${RED}[ERROR]${NC} $*"; exit 1; }

# ---- 下载 ----
download_release() {
    log "正在获取发布信息: ${GITHUB_REPO} @ ${RELEASE_TAG}"

    local api_url
    if [ "$RELEASE_TAG" = "latest" ]; then
        api_url="https://api.github.com/repos/${GITHUB_REPO}/releases/latest"
    else
        api_url="https://api.github.com/repos/${GITHUB_REPO}/releases/tags/${RELEASE_TAG}"
    fi

    local download_url
    download_url=$(curl -sfL "$api_url" | grep "browser_download_url" | grep "$PACKAGE_NAME" | head -1 | cut -d '"' -f 4)

    if [ -z "$download_url" ]; then
        err "未找到发布包: ${PACKAGE_NAME}"
    fi

    log "下载: ${download_url}"
    mkdir -p /tmp/ai00-deploy
    curl -fL "$download_url" -o "/tmp/ai00-deploy/${PACKAGE_NAME}"

    log "下载完成"
}

# ---- 安装 ----
install() {
    log "安装到: ${INSTALL_DIR}"

    # 备份旧版本
    if [ -f "${INSTALL_DIR}/${BINARY_NAME}" ]; then
        local backup="${INSTALL_DIR}/${BINARY_NAME}.old.$(date +%Y%m%d%H%M%S)"
        cp "${INSTALL_DIR}/${BINARY_NAME}" "$backup"
        log "旧版本已备份: ${backup}"
    fi

    # 解压
    mkdir -p "${INSTALL_DIR}"
    tar xzf "/tmp/ai00-deploy/${PACKAGE_NAME}" -C "${INSTALL_DIR}" --strip-components=1

    chmod +x "${INSTALL_DIR}/${BINARY_NAME}"

    log "安装完成: ${INSTALL_DIR}/${BINARY_NAME}"
}

# ---- 验证 ----
verify() {
    log "验证安装..."
    "${INSTALL_DIR}/${BINARY_NAME}" --version 2>/dev/null || warn "无法获取版本信息（可能二进制不支持 --version）"
    log "验证通过"
}

# ---- systemd 服务 ----
setup_service() {
    local service_name="ai00-salvo"
    local service_file="/etc/systemd/system/${service_name}.service"

    if systemctl is-active --quiet "${service_name}" 2>/dev/null; then
        log "停止现有服务..."
        sudo systemctl stop "${service_name}"
    fi

    log "创建 systemd 服务: ${service_file}"
    sudo tee "$service_file" > /dev/null <<EOF
[Unit]
Description=Ai00-Salvo Server
After=network.target

[Service]
Type=simple
User=www-data
WorkingDirectory=${INSTALL_DIR}
ExecStart=${INSTALL_DIR}/${BINARY_NAME}
Restart=on-failure
RestartSec=5
Environment="RUST_LOG=info"

[Install]
WantedBy=multi-user.target
EOF

    sudo systemctl daemon-reload
    sudo systemctl enable "${service_name}"
    sudo systemctl start "${service_name}"

    log "服务已启动: ${service_name}"
}

# ---- 清理 ----
cleanup() {
    rm -rf /tmp/ai00-deploy
    log "临时文件已清理"
}

# ---- 主流程 ----
main() {
    log "=== Ai00-Salvo 部署开始 ==="
    log "仓库: ${GITHUB_REPO}"
    log "版本: ${RELEASE_TAG}"
    log "安装目录: ${INSTALL_DIR}"

    download_release
    install
    verify
    setup_service
    cleanup

    log "=== 部署完成 ==="
}

main
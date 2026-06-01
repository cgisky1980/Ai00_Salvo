import React, { useEffect, useState, useCallback } from 'react'
import {
  Card,
  Tabs,
  Form,
  Input,
  InputNumber,
  Switch,
  Button,
  Spin,
  message,
  Space,
  Divider,
  Select,
  Tag,
  Alert,
} from 'antd'
import {
  SaveOutlined,
  CodeOutlined,
  GlobalOutlined,
  LockOutlined,
  FileTextOutlined,
  MailOutlined,
  SettingOutlined,
} from '@ant-design/icons'
import { api } from '../../api/client'
import { useAuth } from '../../auth/AuthContext'

interface ServerConfig {
  host: string
  port: number
}

interface AdminConfig {
  host: string
  port: number
  path_prefix: string
}

interface ManagerConfig {
  process_log_retention: number
  system_metrics_interval: number
  auto_restart: boolean
}

interface LogConfig {
  level: string
  console: boolean
  console_color: boolean
  file_enabled: boolean
  file_dir: string
  file_rotation: string
  access_log_enabled: boolean
  access_log_dir: string
  vhost_access_logs: boolean
  json_format: boolean
}

interface JwtConfig {
  secret: string
  access_expires: number
  refresh_expires: number
}

interface SmtpConfig {
  host: string
  port: number
  username: string
  password: string
  from: string
  tls: boolean
}

interface AuthConfig {
  enable_email_verification: boolean
  verify_code_ttl: number
  resend_cooldown: number
  code_max_attempts: number
}

interface FullConfig {
  server?: ServerConfig
  admin?: AdminConfig
  manager?: ManagerConfig
  log?: LogConfig
  jwt?: JwtConfig
  smtp?: SmtpConfig
  auth?: AuthConfig
}

const { TextArea } = Input

const Settings: React.FC = () => {
  const [loading, setLoading] = useState(true)
  const [saving, setSaving] = useState(false)
  const [rawMode, setRawMode] = useState(false)
  const [rawJson, setRawJson] = useState('')
  const [rawError, setRawError] = useState('')
  const { isOperator } = useAuth()
  const [formServer] = Form.useForm<ServerConfig>()
  const [formAdmin] = Form.useForm<AdminConfig>()
  const [formManager] = Form.useForm<ManagerConfig>()
  const [formLog] = Form.useForm<LogConfig>()
  const [formJwt] = Form.useForm<JwtConfig>()
  const [formSmtp] = Form.useForm<SmtpConfig>()
  const [formAuth] = Form.useForm<AuthConfig>()

  const loadConfig = useCallback(async () => {
    setLoading(true)
    try {
      const data = await api.getConfig()
      const config = data as unknown as FullConfig
      if (config.server) formServer.setFieldsValue(config.server)
      if (config.admin) formAdmin.setFieldsValue(config.admin)
      if (config.manager) formManager.setFieldsValue(config.manager)
      if (config.log) formLog.setFieldsValue(config.log)
      if (config.jwt) formJwt.setFieldsValue(config.jwt)
      if (config.smtp) formSmtp.setFieldsValue(config.smtp)
      if (config.auth) formAuth.setFieldsValue(config.auth)
      setRawJson(JSON.stringify(data, null, 2))
    } catch {
      message.error('获取配置失败')
    } finally {
      setLoading(false)
    }
  }, [formServer, formAdmin, formManager, formLog, formJwt, formSmtp, formAuth])

  useEffect(() => {
    loadConfig()
  }, [loadConfig])

  const collectFormValues = (): FullConfig => {
    return {
      server: formServer.getFieldsValue(),
      admin: formAdmin.getFieldsValue(),
      manager: formManager.getFieldsValue(),
      log: formLog.getFieldsValue(),
      jwt: formJwt.getFieldsValue(),
      smtp: formSmtp.getFieldsValue(),
      auth: formAuth.getFieldsValue(),
    }
  }

  const handleSave = async () => {
    try {
      setSaving(true)
      const data = collectFormValues()
      await api.updateConfig(data as Record<string, unknown>)
      message.success('配置已保存，部分配置需重启服务后生效')
      await loadConfig()
    } catch {
      message.error('保存失败')
    } finally {
      setSaving(false)
    }
  }

  const handleRawSave = async () => {
    try {
      setRawError('')
      const parsed = JSON.parse(rawJson)
      setSaving(true)
      await api.updateConfig(parsed)
      message.success('配置已保存')
      await loadConfig()
    } catch (e) {
      setRawError(e instanceof SyntaxError ? 'JSON 格式错误' : '保存失败')
    } finally {
      setSaving(false)
    }
  }

  const handleRawChange = (value: string) => {
    setRawJson(value)
    try {
      JSON.parse(value)
      setRawError('')
    } catch (e) {
      setRawError(e instanceof SyntaxError ? 'JSON 格式错误' : '')
    }
  }

  if (loading) {
    return (
      <div style={{ display: 'flex', justifyContent: 'center', alignItems: 'center', height: 400 }}>
        <Spin size="large" />
      </div>
    )
  }

  const tabItems = [
    {
      key: 'server',
      label: (
        <span>
          <GlobalOutlined />
          服务器
        </span>
      ),
      children: (
        <Card size="small">
          <Form form={formServer} layout="vertical" disabled={!isOperator}>
            <Form.Item name="host" label="监听地址" rules={[{ required: true, message: '请输入监听地址' }]}>
              <Input placeholder="0.0.0.0" />
            </Form.Item>
            <Form.Item name="port" label="HTTP 端口" rules={[{ required: true, message: '请输入端口' }]}>
              <InputNumber min={1} max={65535} style={{ width: '100%' }} placeholder="80" />
            </Form.Item>
          </Form>
        </Card>
      ),
    },
    {
      key: 'admin',
      label: (
        <span>
          <LockOutlined />
          管理后台
        </span>
      ),
      children: (
        <Card size="small">
          <Form form={formAdmin} layout="vertical" disabled={!isOperator}>
            <Form.Item name="host" label="监听地址" rules={[{ required: true, message: '请输入监听地址' }]}>
              <Input placeholder="0.0.0.0" />
            </Form.Item>
            <Form.Item name="port" label="管理端口" rules={[{ required: true, message: '请输入端口' }]}>
              <InputNumber min={1} max={65535} style={{ width: '100%' }} placeholder="88" />
            </Form.Item>
            <Form.Item name="path_prefix" label="路径前缀">
              <Input placeholder="/" />
            </Form.Item>
          </Form>
        </Card>
      ),
    },
    {
      key: 'manager',
      label: (
        <span>
          <SettingOutlined />
          进程管理
        </span>
      ),
      children: (
        <Card size="small">
          <Form form={formManager} layout="vertical" disabled={!isOperator}>
            <Form.Item name="process_log_retention" label="进程日志保留条数">
              <InputNumber min={0} style={{ width: '100%' }} />
            </Form.Item>
            <Form.Item name="system_metrics_interval" label="系统指标采集间隔（秒）">
              <InputNumber min={1} style={{ width: '100%' }} />
            </Form.Item>
            <Form.Item name="auto_restart" label="进程异常自动重启" valuePropName="checked">
              <Switch />
            </Form.Item>
          </Form>
        </Card>
      ),
    },
    {
      key: 'log',
      label: (
        <span>
          <FileTextOutlined />
          日志
        </span>
      ),
      children: (
        <Card size="small">
          <Form form={formLog} layout="vertical" disabled={!isOperator}>
            <Form.Item name="level" label="日志级别">
              <Select
                options={[
                  { value: 'trace', label: 'Trace' },
                  { value: 'debug', label: 'Debug' },
                  { value: 'info', label: 'Info' },
                  { value: 'warn', label: 'Warn' },
                  { value: 'error', label: 'Error' },
                ]}
              />
            </Form.Item>
            <Divider plain style={{ margin: '8px 0', fontSize: 12 }}>控制台</Divider>
            <Form.Item name="console" label="启用控制台日志" valuePropName="checked">
              <Switch />
            </Form.Item>
            <Form.Item name="console_color" label="彩色输出" valuePropName="checked">
              <Switch />
            </Form.Item>
            <Divider plain style={{ margin: '8px 0', fontSize: 12 }}>文件日志</Divider>
            <Form.Item name="file_enabled" label="启用文件日志" valuePropName="checked">
              <Switch />
            </Form.Item>
            <Form.Item name="file_dir" label="日志目录">
              <Input placeholder="./logs/server" />
            </Form.Item>
            <Form.Item name="file_rotation" label="日志轮转">
              <Select
                options={[
                  { value: 'daily', label: '按天' },
                  { value: 'hourly', label: '按小时' },
                  { value: 'never', label: '从不' },
                ]}
              />
            </Form.Item>
            <Divider plain style={{ margin: '8px 0', fontSize: 12 }}>访问日志</Divider>
            <Form.Item name="access_log_enabled" label="启用访问日志" valuePropName="checked">
              <Switch />
            </Form.Item>
            <Form.Item name="access_log_dir" label="访问日志目录">
              <Input placeholder="./logs/access" />
            </Form.Item>
            <Form.Item name="vhost_access_logs" label="VHost 访问日志" valuePropName="checked">
              <Switch />
            </Form.Item>
            <Form.Item name="json_format" label="JSON 格式输出" valuePropName="checked">
              <Switch />
            </Form.Item>
          </Form>
        </Card>
      ),
    },
    {
      key: 'jwt',
      label: (
        <span>
          <LockOutlined />
          JWT 认证
        </span>
      ),
      children: (
        <Card size="small">
          <Alert
            message="JWT Secret 仅在首次设置时显示，后续不会明文显示。如需修改，请填写新的 Secret 值。"
            type="warning"
            showIcon
            style={{ marginBottom: 16 }}
          />
          <Form form={formJwt} layout="vertical" disabled={!isOperator}>
            <Form.Item name="secret" label="JWT 密钥" rules={[{ required: true }]}>
              <Input.Password placeholder="修改时请填写新密钥，不修改请留空" />
            </Form.Item>
            <Form.Item name="access_expires" label="Access Token 有效期（秒）">
              <InputNumber min={60} style={{ width: '100%' }} />
            </Form.Item>
            <Form.Item name="refresh_expires" label="Refresh Token 有效期（秒）">
              <InputNumber min={60} style={{ width: '100%' }} />
            </Form.Item>
          </Form>
        </Card>
      ),
    },
    {
      key: 'smtp',
      label: (
        <span>
          <MailOutlined />
          邮件服务
        </span>
      ),
      children: (
        <Card size="small">
          <Form form={formSmtp} layout="vertical" disabled={!isOperator}>
            <Form.Item name="host" label="SMTP 服务器" rules={[{ required: true }]}>
              <Input placeholder="smtp.example.com" />
            </Form.Item>
            <Form.Item name="port" label="端口">
              <InputNumber min={1} max={65535} style={{ width: '100%' }} placeholder="465" />
            </Form.Item>
            <Form.Item name="username" label="用户名">
              <Input placeholder="noreply@example.com" />
            </Form.Item>
            <Form.Item name="password" label="密码/授权码">
              <Input.Password placeholder="填写后将覆盖现有密码" />
            </Form.Item>
            <Form.Item name="from" label="发件人">
              <Input placeholder="服务名称 <noreply@example.com>" />
            </Form.Item>
            <Form.Item name="tls" label="启用 TLS" valuePropName="checked">
              <Switch />
            </Form.Item>
          </Form>
        </Card>
      ),
    },
    {
      key: 'auth',
      label: (
        <span>
          <LockOutlined />
          Auth 认证
        </span>
      ),
      children: (
        <Card size="small">
          <Form form={formAuth} layout="vertical" disabled={!isOperator}>
            <Form.Item name="enable_email_verification" label="启用邮箱验证" valuePropName="checked">
              <Switch />
            </Form.Item>
            <Form.Item name="verify_code_ttl" label="验证码有效期（秒）">
              <InputNumber min={30} style={{ width: '100%' }} placeholder="300" />
            </Form.Item>
            <Form.Item name="resend_cooldown" label="验证码发送冷却时间（秒）">
              <InputNumber min={10} style={{ width: '100%' }} placeholder="60" />
            </Form.Item>
            <Form.Item name="code_max_attempts" label="验证码最大尝试次数">
              <InputNumber min={1} max={20} style={{ width: '100%' }} placeholder="5" />
            </Form.Item>
          </Form>
        </Card>
      ),
    },
    {
      key: 'raw',
      label: (
        <span>
          <CodeOutlined />
          JSON 编辑器
        </span>
      ),
      children: (
        <Card
          size="small"
          title={
            <Space>
              <Tag color="orange">高级</Tag>
              <span>直接编辑 JSON 配置</span>
            </Space>
          }
          extra={
            <Button
              type="primary"
              icon={<SaveOutlined />}
              onClick={handleRawSave}
              loading={saving}
              disabled={!isOperator || !!rawError}
            >
              保存
            </Button>
          }
        >
          {rawError && (
            <Alert
              message={rawError}
              type="error"
              showIcon
              style={{ marginBottom: 8 }}
              closable
              onClose={() => setRawError('')}
            />
          )}
          <TextArea
            rows={25}
            value={rawJson}
            onChange={(e) => handleRawChange(e.target.value)}
            disabled={!isOperator}
            style={{
              fontFamily: 'Monaco, Menlo, "Ubuntu Mono", Consolas, monospace',
              fontSize: 13,
              resize: 'vertical',
              backgroundColor: rawError ? '#fff2f0' : '#fafafa',
            }}
          />
        </Card>
      ),
    },
  ]

  return (
    <div>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 16 }}>
        <h2 style={{ margin: 0 }}>系统设置</h2>
        <Space>
          <Button
            type={rawMode ? 'primary' : 'default'}
            icon={<CodeOutlined />}
            onClick={() => setRawMode(!rawMode)}
          >
            {rawMode ? '表单模式' : 'JSON 模式'}
          </Button>
          {isOperator && (
            <Button
              type="primary"
              icon={<SaveOutlined />}
              onClick={handleSave}
              loading={saving}
            >
              保存配置
            </Button>
          )}
        </Space>
      </div>

      <Tabs
        items={tabItems}
        tabPosition="left"
        style={{ height: rawMode ? undefined : 520 }}
      />
    </div>
  )
}

export default Settings

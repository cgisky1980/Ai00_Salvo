import React from 'react'
import { Form, Input, Button, Card, Typography, Space, message } from 'antd'
import { LoginOutlined } from '@ant-design/icons'
import { useAuth } from '../../auth/AuthContext'

const { Title } = Typography

const Login: React.FC = () => {
  const { login } = useAuth()
  const [form] = Form.useForm()

  const onFinish = async (values: { username: string; password: string }) => {
    try {
      await login(values.username, values.password)
    } catch (err: any) {
      message.error(err?.response?.data?.message || '登录失败')
    }
  }

  return (
    <div
      style={{
        height: '100vh',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        background: 'linear-gradient(135deg, #1677ff 0%, #001529 100%)',
      }}
    >
      <Card style={{ width: 420, borderRadius: 12, boxShadow: '0 8px 24px rgba(0,0,0,0.15)' }}>
        <Space direction="vertical" align="center" style={{ width: '100%', marginBottom: 24 }}>
          <Title level={3} style={{ margin: 0 }}>Ai00 Salvo</Title>
          <Typography.Text type="secondary">系统管理后台</Typography.Text>
        </Space>
        <Form form={form} layout="vertical" onFinish={onFinish}>
          <Form.Item
            label="用户名"
            name="username"
            rules={[{ required: true, message: '请输入用户名' }]}
          >
            <Input placeholder="admin" />
          </Form.Item>
          <Form.Item
            label="密码"
            name="password"
            rules={[{ required: true, message: '请输入密码' }]}
          >
            <Input.Password placeholder="******" />
          </Form.Item>
          <Form.Item>
            <Button type="primary" htmlType="submit" icon={<LoginOutlined />} block>
              登录
            </Button>
          </Form.Item>
        </Form>
      </Card>
    </div>
  )
}

export default Login

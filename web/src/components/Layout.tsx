import React, { useState } from 'react'
import { Outlet, useLocation, useNavigate } from 'react-router-dom'
import {
  Layout as AntLayout,
  Menu,
  Avatar,
  Dropdown,
  Button,
  Space,
  Typography,
  Modal,
  Form,
  Input,
  message,
} from 'antd'
import {
  DashboardOutlined,
  GlobalOutlined,
  CodeOutlined,
  ApiOutlined,
  UserOutlined,
  SettingOutlined,
  FolderOutlined,
  LogoutOutlined,
  MoonOutlined,
  SunOutlined,
  LockOutlined,
} from '@ant-design/icons'
import { useAuth } from '../auth/AuthContext'
import { api } from '../api/client'

const { Header, Sider, Content } = AntLayout
const { Text } = Typography

interface LayoutProps {
  isDark: boolean
  setIsDark: (v: boolean) => void
}

const Layout: React.FC<LayoutProps> = ({ isDark, setIsDark }) => {
  const navigate = useNavigate()
  const location = useLocation()
  const { user, logout } = useAuth()
  const [pwdModalOpen, setPwdModalOpen] = useState(false)
  const [pwdLoading, setPwdLoading] = useState(false)
  const [pwdForm] = Form.useForm()

  const menuItems = [
    { key: '/dashboard', icon: <DashboardOutlined />, label: '仪表盘', roles: ['admin', 'operator', 'viewer'] },
    { key: '/vhosts', icon: <GlobalOutlined />, label: '虚拟主机', roles: ['admin', 'operator', 'viewer'] },
    { key: '/processes', icon: <CodeOutlined />, label: '进程管理', roles: ['admin', 'operator', 'viewer'] },
    { key: '/plugins', icon: <ApiOutlined />, label: '插件', roles: ['admin', 'operator', 'viewer'] },
    { key: '/files', icon: <FolderOutlined />, label: '文件管理', roles: ['admin', 'operator', 'viewer'] },
    { key: '/users', icon: <UserOutlined />, label: '用户管理', roles: ['admin'] },
    { key: '/settings', icon: <SettingOutlined />, label: '系统设置', roles: ['admin', 'operator'] },
  ]

  const visibleItems = menuItems.filter((item) => item.roles.includes(user?.role || ''))

  const handleMenuClick = ({ key }: { key: string }) => {
    navigate(key)
  }

  const handleChangePassword = async (values: { old_password: string; new_password: string }) => {
    setPwdLoading(true)
    try {
      await api.changePassword(values.old_password, values.new_password)
      message.success('密码修改成功，请重新登录')
      setPwdModalOpen(false)
      pwdForm.resetFields()
      logout()
    } catch (err: any) {
      message.error(err.response?.data || '修改密码失败')
    } finally {
      setPwdLoading(false)
    }
  }

  const userMenuItems = [
    { key: 'password', icon: <LockOutlined />, label: '修改密码', onClick: () => setPwdModalOpen(true) },
    { key: 'logout', icon: <LogoutOutlined />, label: '退出登录', onClick: logout },
  ]

  return (
    <AntLayout style={{ minHeight: '100vh' }}>
      <Sider theme={isDark ? 'dark' : 'light'} width={220}>
        <div
          style={{
            height: 64,
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            fontSize: 18,
            fontWeight: 'bold',
            borderBottom: `1px solid ${isDark ? '#333' : '#f0f0f0'}`,
            color: isDark ? '#fff' : '#001529',
          }}
        >
          Ai00 Salvo
        </div>
        <Menu
          theme={isDark ? 'dark' : 'light'}
          mode="inline"
          selectedKeys={[location.pathname]}
          items={visibleItems.map((item) => ({ key: item.key, icon: item.icon, label: item.label }))}
          onClick={handleMenuClick}
        />
      </Sider>
      <AntLayout>
        <Header
          style={{
            background: isDark ? '#141414' : '#fff',
            padding: '0 24px',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            borderBottom: `1px solid ${isDark ? '#333' : '#f0f0f0'}`,
          }}
        >
          <Text strong style={{ color: isDark ? '#fff' : 'inherit' }}>
            {menuItems.find((i) => i.key === location.pathname)?.label || ''}
          </Text>
          <Space>
            <Button
              type="text"
              icon={isDark ? <SunOutlined /> : <MoonOutlined />}
              onClick={() => setIsDark(!isDark)}
            />
            <Dropdown menu={{ items: userMenuItems }} placement="bottomRight">
              <Space style={{ cursor: 'pointer' }}>
                <Avatar style={{ backgroundColor: '#1890ff' }} icon={<UserOutlined />} />
                <Text style={{ color: isDark ? '#fff' : 'inherit' }}>{user?.username}</Text>
              </Space>
            </Dropdown>
          </Space>
        </Header>
        <Content
          style={{
            margin: 24,
            padding: 24,
            background: isDark ? '#1f1f1f' : '#fff',
            borderRadius: 8,
          }}
        >
          <Outlet />
        </Content>
      </AntLayout>

      <Modal
        title="修改密码"
        open={pwdModalOpen}
        onCancel={() => {
          setPwdModalOpen(false)
          pwdForm.resetFields()
        }}
        onOk={() => pwdForm.submit()}
        confirmLoading={pwdLoading}
        destroyOnClose
      >
        <Form form={pwdForm} layout="vertical" onFinish={handleChangePassword}>
          <Form.Item
            name="old_password"
            label="当前密码"
            rules={[{ required: true, message: '请输入当前密码' }]}
          >
            <Input.Password placeholder="当前密码" />
          </Form.Item>
          <Form.Item
            name="new_password"
            label="新密码"
            rules={[{ required: true, message: '请输入新密码' }, { min: 6, message: '密码至少6位' }]}
          >
            <Input.Password placeholder="新密码" />
          </Form.Item>
          <Form.Item
            name="confirm_password"
            label="确认新密码"
            rules={[
              { required: true, message: '请确认新密码' },
              ({ getFieldValue }) => ({
                validator(_, value) {
                  if (!value || getFieldValue('new_password') === value) {
                    return Promise.resolve()
                  }
                  return Promise.reject(new Error('两次输入的密码不一致'))
                },
              }),
            ]}
          >
            <Input.Password placeholder="确认新密码" />
          </Form.Item>
        </Form>
      </Modal>
    </AntLayout>
  )
}

export default Layout

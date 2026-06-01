import React, { useEffect, useState } from 'react'
import { Table, Tag, Spin, message, Button, Modal, Form, Input } from 'antd'
import { LockOutlined } from '@ant-design/icons'
import { api } from '../../api/client'
import type { User } from '../../api/client'

const Users: React.FC = () => {
  const [data, setData] = useState<User[]>([])
  const [loading, setLoading] = useState(false)
  const [pwdModalOpen, setPwdModalOpen] = useState(false)
  const [pwdLoading, setPwdLoading] = useState(false)
  const [pwdForm] = Form.useForm()
  const [selectedUser, setSelectedUser] = useState<User | null>(null)

  useEffect(() => {
    fetchUsers()
  }, [])

  const fetchUsers = () => {
    setLoading(true)
    api
      .getUsers()
      .then(setData)
      .catch(() => message.error('获取用户列表失败'))
      .finally(() => setLoading(false))
  }

  const handleChangePassword = (record: User) => {
    setSelectedUser(record)
    pwdForm.resetFields()
    setPwdModalOpen(true)
  }

  const handlePwdSubmit = async () => {
    try {
      const values = await pwdForm.validateFields()
      setPwdLoading(true)
      await api.changePassword(values.old_password, values.new_password)
      message.success('密码修改成功')
      setPwdModalOpen(false)
      pwdForm.resetFields()
    } catch (err: any) {
      if (err.response?.status === 403) {
        message.error('旧密码错误')
      } else if (err.response?.status === 401) {
        message.error('未登录或登录已过期')
      } else {
        message.error('修改密码失败')
      }
    } finally {
      setPwdLoading(false)
    }
  }

  const columns = [
    { title: 'ID', dataIndex: 'id', key: 'id' },
    { title: '用户名', dataIndex: 'username', key: 'username' },
    {
      title: '角色',
      dataIndex: 'role',
      key: 'role',
      render: (role: string) => (
        <Tag color={role === 'admin' ? 'red' : role === 'operator' ? 'blue' : 'default'}>
          {role}
        </Tag>
      ),
    },
    {
      title: '操作',
      key: 'action',
      render: (_: any, record: User) => (
        <Button
          icon={<LockOutlined />}
          size="small"
          onClick={() => handleChangePassword(record)}
        >
          修改密码
        </Button>
      ),
    },
  ]

  return (
    <div>
      <h2 style={{ marginTop: 0 }}>用户管理</h2>
      <Spin spinning={loading}>
        <Table rowKey="id" columns={columns} dataSource={data} />
      </Spin>

      <Modal
        open={pwdModalOpen}
        title={`修改密码 - ${selectedUser?.username || ''}`}
        onCancel={() => {
          setPwdModalOpen(false)
          pwdForm.resetFields()
        }}
        onOk={handlePwdSubmit}
        confirmLoading={pwdLoading}
        destroyOnClose
      >
        <Form form={pwdForm} layout="vertical">
          <Form.Item
            name="old_password"
            label="旧密码"
            rules={[{ required: true, message: '请输入旧密码' }]}
          >
            <Input.Password placeholder="请输入旧密码" />
          </Form.Item>
          <Form.Item
            name="new_password"
            label="新密码"
            rules={[
              { required: true, message: '请输入新密码' },
              { min: 4, message: '密码至少 4 位' },
            ]}
          >
            <Input.Password placeholder="请输入新密码" />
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
            <Input.Password placeholder="请再次输入新密码" />
          </Form.Item>
        </Form>
      </Modal>
    </div>
  )
}

export default Users

import React, { useEffect, useState } from 'react'
import { Table, Button, Space, Modal, Form, Input, message, Popconfirm, Drawer, Tag } from 'antd'
import {
  PlusOutlined,
  PlayCircleOutlined,
  StopOutlined,
  DeleteOutlined,
  FileTextOutlined,
} from '@ant-design/icons'
import { api } from '../../api/client'
import type { ProcessItem, StartProcessRequest } from '../../api/client'
import { useAuth } from '../../auth/AuthContext'

const Processes: React.FC = () => {
  const [data, setData] = useState<ProcessItem[]>([])
  const [loading, setLoading] = useState(false)
  const [modalOpen, setModalOpen] = useState(false)
  const [logOpen, setLogOpen] = useState(false)
  const [logContent, setLogContent] = useState('')
  const [logLoading, setLogLoading] = useState(false)
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [form] = Form.useForm()
  const { isOperator } = useAuth()

  const fetch = async () => {
    setLoading(true)
    try {
      const res = await api.getProcesses()
      setData(res)
    } catch {
      message.error('获取进程列表失败')
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    fetch()
    const timer = setInterval(fetch, 5000)
    return () => clearInterval(timer)
  }, [])

  const handleStart = async (values: StartProcessRequest & { args?: string }) => {
    try {
      const payload: StartProcessRequest = {
        command: values.command,
        name: values.name,
        args: values.args ? values.args.split(' ') : [],
      }
      await api.startProcess(payload)
      message.success('启动成功')
      setModalOpen(false)
      fetch()
    } catch {
      message.error('启动失败')
    }
  }

  const handleStop = async (id: string) => {
    try {
      await api.stopProcess(id)
      message.success('停止命令已发送')
      fetch()
    } catch {
      message.error('停止失败')
    }
  }

  const handleDelete = async (id: string) => {
    try {
      await api.deleteProcess(id)
      message.success('删除成功')
      fetch()
    } catch {
      message.error('删除失败')
    }
  }

  const showLogs = async (id: string) => {
    setSelectedId(id)
    setLogOpen(true)
    setLogLoading(true)
    try {
      const res = await api.getProcessLogs(id)
      setLogContent(typeof res === 'string' ? res : JSON.stringify(res, null, 2))
    } catch {
      message.error('获取日志失败')
    } finally {
      setLogLoading(false)
    }
  }

  const columns = [
    { title: 'ID', dataIndex: 'id', key: 'id' },
    { title: '名称', dataIndex: 'name', key: 'name' },
    { title: 'PID', dataIndex: 'pid', key: 'pid' },
    {
      title: '状态',
      dataIndex: 'status',
      key: 'status',
      render: (status: string) => (
        <Tag color={status === 'running' ? 'green' : status === 'stopped' ? 'orange' : 'default'}>
          {status}
        </Tag>
      ),
    },
    {
      title: 'CPU',
      dataIndex: 'cpu',
      key: 'cpu',
      render: (v: number) => `${v.toFixed(1)}%`,
    },
    {
      title: '内存',
      dataIndex: 'memory',
      key: 'memory',
      render: (v: number) => `${(v / 1024 / 1024).toFixed(2)} MB`,
    },
    { title: '启动时间', dataIndex: 'start_time', key: 'start_time' },
    {
      title: '操作',
      key: 'action',
      render: (_: any, record: ProcessItem) => (
        <Space>
          {isOperator && (
            <>
              {record.status === 'running' ? (
                <Button icon={<StopOutlined />} onClick={() => handleStop(record.id)}>
                  停止
                </Button>
              ) : (
                <Button
                  icon={<PlayCircleOutlined />}
                  onClick={() => {
                    Modal.confirm({
                      title: '启动进程',
                      content: `确定启动 ${record.name} 吗？`,
                      onOk: async () => {
                        try {
                          await api.startProcess({
                            command: record.name,
                            name: record.name,
                          })
                          fetch()
                        } catch {
                          message.error('启动失败')
                        }
                      },
                    })
                  }}
                >
                  启动
                </Button>
              )}
              <Popconfirm title="确定删除吗？" onConfirm={() => handleDelete(record.id)}>
                <Button danger icon={<DeleteOutlined />}>
                  删除
                </Button>
              </Popconfirm>
            </>
          )}
          <Button icon={<FileTextOutlined />} onClick={() => showLogs(record.id)}>
            日志
          </Button>
        </Space>
      ),
    },
  ]

  return (
    <div>
      <div
        style={{
          marginBottom: 16,
          display: 'flex',
          justifyContent: 'space-between',
          alignItems: 'center',
        }}
      >
        <h2 style={{ margin: 0 }}>进程管理</h2>
        {isOperator && (
          <Button
            type="primary"
            icon={<PlusOutlined />}
            onClick={() => {
              form.resetFields()
              setModalOpen(true)
            }}
          >
            新建进程
          </Button>
        )}
      </div>
      <Table rowKey="id" columns={columns} dataSource={data} loading={loading} />
      <Modal
        open={modalOpen}
        title="新建进程"
        onCancel={() => setModalOpen(false)}
        onOk={() => form.submit()}
      >
        <Form form={form} layout="vertical" onFinish={handleStart}>
          <Form.Item name="name" label="进程名称" rules={[{ required: true }]}>
            <Input />
          </Form.Item>
          <Form.Item name="command" label="命令" rules={[{ required: true }]}>
            <Input />
          </Form.Item>
          <Form.Item name="args" label="参数 (空格分隔)">
            <Input placeholder="--port 8080 --verbose" />
          </Form.Item>
        </Form>
      </Modal>
      <Drawer
        title={`进程日志 ${selectedId}`}
        placement="right"
        width={600}
        onClose={() => setLogOpen(false)}
        open={logOpen}
      >
        <pre style={{ whiteSpace: 'pre-wrap', wordBreak: 'break-all' }}>
          {logLoading ? '加载中...' : logContent}
        </pre>
      </Drawer>
    </div>
  )
}

export default Processes

import React, { useEffect, useState } from 'react'
import { Table, Button, Space, Modal, Form, Input, Switch, message, Popconfirm, Tag, Checkbox, Descriptions, Badge, Tooltip } from 'antd'
import { PlusOutlined, EditOutlined, DeleteOutlined, SafetyCertificateOutlined, EyeOutlined, FileTextOutlined } from '@ant-design/icons'
import { api } from '../../api/client'
import type { VHost, CreateVHostRequest, SslStatus, VHostLogs } from '../../api/client'
import { useAuth } from '../../auth/AuthContext'

const VHosts: React.FC = () => {
  const [data, setData] = useState<VHost[]>([])
  const [loading, setLoading] = useState(false)
  const [modalOpen, setModalOpen] = useState(false)
  const [editing, setEditing] = useState<VHost | null>(null)
  const [form] = Form.useForm()
  const { isOperator } = useAuth()

  const [sslDetailOpen, setSslDetailOpen] = useState(false)
  const [sslDetail, setSslDetail] = useState<SslStatus | null>(null)
  const [sslDetailLoading, setSslDetailLoading] = useState(false)
  const [sslDetailVhost, setSslDetailVhost] = useState<VHost | null>(null)

  const [logsOpen, setLogsOpen] = useState(false)
  const [logs, setLogs] = useState<VHostLogs | null>(null)
  const [logsLoading, setLogsLoading] = useState(false)
  const [logsVhost, setLogsVhost] = useState<VHost | null>(null)

  const fetch = async () => {
    setLoading(true)
    try {
      const res = await api.getVHosts()
      setData(res)
    } catch {
      message.error('获取虚拟主机失败')
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    fetch()
  }, [])

  const handleAdd = () => {
    setEditing(null)
    form.resetFields()
    setModalOpen(true)
  }

  const handleEdit = (record: VHost) => {
    setEditing(record)
    form.setFieldsValue({
      ...record,
      server_name: record.server_name.join(', '),
      listen: String(record.listen),
    })
    setModalOpen(true)
  }

  const handleDelete = async (id: string) => {
    try {
      await api.deleteVHost(id)
      message.success('删除成功')
      fetch()
    } catch {
      message.error('删除失败')
    }
  }

  const handleSubmit = async (rawValues: any) => {
    const values: CreateVHostRequest = {
      name: rawValues.name,
      server_name: (rawValues.server_name as string).split(/[,\s]+/).filter(Boolean),
      listen: Number(rawValues.listen) || 80,
      root: rawValues.root || undefined,
      proxy_enabled: !!rawValues.proxy_enabled,
      upstream: rawValues.upstream || undefined,
      ssl_enabled: !!rawValues.ssl_enabled,
      acme_email: rawValues.acme_email || undefined,
      auto_ssl: rawValues.ssl_enabled ? rawValues.auto_ssl !== false : undefined,
      force_https: rawValues.ssl_enabled ? rawValues.force_https !== false : undefined,
    }

    try {
      if (editing) {
        await api.updateVHost(editing.id, values)
        message.success('更新成功')
      } else {
        await api.createVHost(values)
        message.success('创建成功')
      }
      setModalOpen(false)
      fetch()
    } catch {
      message.error('保存失败')
    }
  }

  const handleApplySSL = async (record: VHost) => {
    try {
      await api.applyVHostSSL(record.id, { email: record.acme_email })
      message.success("Let's Encrypt 证书申请已提交，请稍后刷新查看状态")
      fetch()
    } catch {
      message.error('SSL 申请失败')
    }
  }

  const handleShowSslDetail = async (record: VHost) => {
    setSslDetailVhost(record)
    setSslDetailOpen(true)
    setSslDetailLoading(true)
    try {
      const status = await api.getVHostSSLStatus(record.id)
      setSslDetail(status)
    } catch {
      message.error('获取证书详情失败')
      setSslDetail(null)
    } finally {
      setSslDetailLoading(false)
    }
  }

  const handleShowLogs = async (record: VHost) => {
    setLogsVhost(record)
    setLogsOpen(true)
    setLogsLoading(true)
    try {
      const result = await api.getVHostLogs(record.id, 200)
      setLogs(result)
    } catch {
      message.error('获取日志失败')
      setLogs(null)
    } finally {
      setLogsLoading(false)
    }
  }

  const renderSslTag = (record: VHost) => {
    if (!record.ssl_enabled) return <Tag>禁用</Tag>
    if (record.ssl_issuer === "Let's Encrypt") {
      return (
        <span onClick={() => handleShowSslDetail(record)} style={{ cursor: 'pointer' }}>
          <Tooltip title="点击查看证书详情">
            <Tag color="green">Let's Encrypt</Tag>
          </Tooltip>
        </span>
      )
    }
    if (record.ssl_issuer === 'Self-Signed') {
      return (
        <span onClick={() => handleShowSslDetail(record)} style={{ cursor: 'pointer' }}>
          <Tooltip title="点击查看证书详情">
            <Tag color="orange">自签名</Tag>
          </Tooltip>
        </span>
      )
    }
    return (
      <span onClick={() => handleShowSslDetail(record)} style={{ cursor: 'pointer' }}>
        <Tooltip title="点击查看证书详情">
          <Tag color="green">启用</Tag>
        </Tooltip>
      </span>
    )
  }

  const columns = [
    { title: '名称', dataIndex: 'name', key: 'name' },
    {
      title: '域名',
      dataIndex: 'server_name',
      key: 'server_name',
      render: (v: string[]) => v.join(', '),
    },
    { title: '监听端口', dataIndex: 'listen', key: 'listen' },
    { title: '根目录', dataIndex: 'root', key: 'root' },
    {
      title: '代理',
      dataIndex: 'proxy_enabled',
      key: 'proxy_enabled',
      render: (v: boolean) => (v ? <Tag color="blue">启用</Tag> : <Tag>禁用</Tag>),
    },
    {
      title: 'SSL',
      key: 'ssl',
      render: (_: any, record: VHost) => renderSslTag(record),
    },
    { title: '状态', dataIndex: 'status', key: 'status' },
    {
      title: '操作',
      key: 'action',
      render: (_: any, record: VHost) => (
        <Space>
          {isOperator && (
            <>
              <Button icon={<EditOutlined />} onClick={() => handleEdit(record)}>
                编辑
              </Button>
              {record.ssl_enabled && (
                <Button icon={<EyeOutlined />} onClick={() => handleShowSslDetail(record)}>
                  证书详情
                </Button>
              )}
              {!record.ssl_enabled && (
                <Button icon={<SafetyCertificateOutlined />} onClick={() => handleApplySSL(record)}>
                  申请 SSL
                </Button>
              )}
              <Button icon={<FileTextOutlined />} onClick={() => handleShowLogs(record)}>
                日志
              </Button>
              <Popconfirm title="确定删除吗？" onConfirm={() => handleDelete(record.id)}>
                <Button danger icon={<DeleteOutlined />}>
                  删除
                </Button>
              </Popconfirm>
            </>
          )}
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
        <h2 style={{ margin: 0 }}>虚拟主机</h2>
        {isOperator && (
          <Button type="primary" icon={<PlusOutlined />} onClick={handleAdd}>
            新增
          </Button>
        )}
      </div>
      <Table rowKey="id" columns={columns} dataSource={data} loading={loading} />

      <Modal
        open={modalOpen}
        title={editing ? '编辑虚拟主机' : '新增虚拟主机'}
        onCancel={() => setModalOpen(false)}
        onOk={() => form.submit()}
        destroyOnClose
      >
        <Form form={form} layout="vertical" onFinish={handleSubmit}>
          <Form.Item name="name" label="名称" rules={[{ required: true }]}>
            <Input onChange={(e) => {
              const name = e.target.value.trim()
              const proxy = form.getFieldValue('proxy_enabled')
              const root = form.getFieldValue('root')
              if (!proxy && name && (!root || root.trim() === '')) {
                form.setFieldsValue({ root: `./sites/${name}` })
              }
            }} />
          </Form.Item>
          <Form.Item name="server_name" label="域名（多个用逗号分隔）" rules={[{ required: true }]}>
            <Input placeholder="example.com, www.example.com" />
          </Form.Item>
          <Form.Item name="listen" label="监听端口" rules={[{ required: true }]}>
            <Input placeholder="80" />
          </Form.Item>
          <Form.Item name="proxy_enabled" label="启用代理" valuePropName="checked">
            <Switch onChange={(checked) => {
              if (!checked) {
                const name = (form.getFieldValue('name') || '').trim()
                const root = form.getFieldValue('root')
                if (name && (!root || root.trim() === '')) {
                  form.setFieldsValue({ root: `./sites/${name}` })
                }
              } else {
                form.setFieldsValue({ root: undefined })
              }
            }} />
          </Form.Item>
          <Form.Item
            noStyle
            shouldUpdate={(prev, cur) => prev.proxy_enabled !== cur.proxy_enabled}
          >
            {({ getFieldValue }) =>
              getFieldValue('proxy_enabled') ? (
                <Form.Item name="upstream" label="上游地址" rules={[{ required: true }]}>
                  <Input placeholder="http://127.0.0.1:3000" />
                </Form.Item>
              ) : (
                <Form.Item name="root" label="根目录">
                  <Input placeholder="自动填充为 ./sites/{名称}" />
                </Form.Item>
              )
            }
          </Form.Item>
          <Form.Item name="ssl_enabled" label="启用 SSL" valuePropName="checked">
            <Switch />
          </Form.Item>
          <Form.Item
            noStyle
            shouldUpdate={(prev, cur) => prev.ssl_enabled !== cur.ssl_enabled}
          >
            {({ getFieldValue }) =>
              getFieldValue('ssl_enabled') ? (
                <>
                  <Form.Item name="auto_ssl" label="自动申请免费 SSL" valuePropName="checked" initialValue={true}>
                    <Switch />
                  </Form.Item>
                  <Form.Item name="force_https" label="强制 HTTPS 跳转" valuePropName="checked" initialValue={true}>
                    <Switch />
                  </Form.Item>
                  <Form.Item
                    noStyle
                    shouldUpdate={(prev, cur) => prev.auto_ssl !== cur.auto_ssl}
                  >
                    {({ getFieldValue: getFieldValue2 }) =>
                      getFieldValue2('auto_ssl') !== false ? (
                        <>
                          <Form.Item name="acme_email" label="ACME 联系邮箱" rules={[{ required: true, type: 'email' }]}>
                            <Input placeholder="admin@example.com" />
                          </Form.Item>
                          <Form.Item
                            name="accept_tos"
                            valuePropName="checked"
                            rules={[{
                              validator: (_, value) =>
                                value ? Promise.resolve() : Promise.reject(new Error('请同意服务条款')),
                            }]}
                          >
                            <Checkbox>同意 Let's Encrypt 服务条款</Checkbox>
                          </Form.Item>
                        </>
                      ) : null
                    }
                  </Form.Item>
                </>
              ) : null
            }
          </Form.Item>
        </Form>
      </Modal>

      <Modal
        open={sslDetailOpen}
        title={`证书详情 - ${sslDetailVhost?.name || ''}`}
        onCancel={() => setSslDetailOpen(false)}
        footer={null}
        width={560}
      >
        {sslDetailLoading ? (
          <div style={{ textAlign: 'center', padding: 40 }}>加载中...</div>
        ) : sslDetail ? (
          <Descriptions bordered column={1} size="small">
            <Descriptions.Item label="SSL 状态">
              {sslDetail.enabled ? (
                <Badge status="success" text="已启用" />
              ) : (
                <Badge status="default" text="已禁用" />
              )}
            </Descriptions.Item>
            <Descriptions.Item label="证书签发">
              {sslDetail.issued ? (
                <Badge status="success" text="已签发" />
              ) : (
                <Badge status="warning" text="未签发" />
              )}
            </Descriptions.Item>
            <Descriptions.Item label="签发机构">{sslDetail.issuer || '-'}</Descriptions.Item>
            <Descriptions.Item label="域名">{sslDetail.domains.join(', ') || '-'}</Descriptions.Item>
            <Descriptions.Item label="生效时间">{sslDetail.not_before || '-'}</Descriptions.Item>
            <Descriptions.Item label="过期时间">{sslDetail.not_after || '-'}</Descriptions.Item>
            <Descriptions.Item label="剩余天数">
              {sslDetail.days_remaining !== undefined ? (
                sslDetail.days_remaining > 30 ? (
                  <Tag color="green">{sslDetail.days_remaining} 天</Tag>
                ) : sslDetail.days_remaining > 7 ? (
                  <Tag color="orange">{sslDetail.days_remaining} 天</Tag>
                ) : (
                  <Tag color="red">{sslDetail.days_remaining} 天</Tag>
                )
              ) : (
                '-'
              )}
            </Descriptions.Item>
          </Descriptions>
        ) : (
          <div style={{ textAlign: 'center', padding: 40, color: '#999' }}>暂无证书信息</div>
        )}
      </Modal>

      <Modal
        open={logsOpen}
        title={`访问日志 - ${logsVhost?.name || ''}`}
        onCancel={() => setLogsOpen(false)}
        footer={null}
        width={800}
      >
        {logsLoading ? (
          <div style={{ textAlign: 'center', padding: 40 }}>加载中...</div>
        ) : logs ? (
          <div>
            <div style={{ marginBottom: 8, color: '#999' }}>共 {logs.total} 条记录（显示最近 {logs.lines.length} 条）</div>
            <pre style={{
              background: '#1e1e1e',
              color: '#d4d4d4',
              padding: 16,
              borderRadius: 6,
              maxHeight: 500,
              overflow: 'auto',
              fontSize: 12,
              lineHeight: 1.6,
              whiteSpace: 'pre-wrap',
              wordBreak: 'break-all',
            }}>
              {logs.lines.length > 0 ? logs.lines.join('\n') : '暂无日志'}
            </pre>
          </div>
        ) : (
          <div style={{ textAlign: 'center', padding: 40, color: '#999' }}>暂无日志数据</div>
        )}
      </Modal>
    </div>
  )
}

export default VHosts

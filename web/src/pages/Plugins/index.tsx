import React, { useEffect, useState } from 'react'
import { Card, Button, List, Modal, Form, Input, message } from 'antd'
import { PlayCircleOutlined } from '@ant-design/icons'
import { api } from '../../api/client'
import type { Plugin, RunPluginRequest } from '../../api/client'
import { useAuth } from '../../auth/AuthContext'

const Plugins: React.FC = () => {
  const [plugins, setPlugins] = useState<Plugin[]>([])
  const [loading, setLoading] = useState(false)
  const [modalOpen, setModalOpen] = useState(false)
  const [selectedPlugin, setSelectedPlugin] = useState<Plugin | null>(null)
  const [output, setOutput] = useState('')
  const [outputOpen, setOutputOpen] = useState(false)
  const [outputLoading, setOutputLoading] = useState(false)
  const [form] = Form.useForm()
  const { isOperator } = useAuth()

  const fetch = async () => {
    setLoading(true)
    try {
      const res = await api.getPlugins()
      setPlugins(res)
    } catch {
      message.error('获取插件列表失败')
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    fetch()
  }, [])

  const handleRun = async (values: { args?: string }) => {
    if (!selectedPlugin) return
    setOutputLoading(true)
    setOutputOpen(true)
    try {
      const payload: RunPluginRequest = {
        name: selectedPlugin.name,
        args: values.args ? JSON.parse(values.args) : undefined,
      }
      const res = await api.runPlugin(payload)
      setOutput(JSON.stringify(res, null, 2))
    } catch (err: any) {
      setOutput(err?.response?.data?.message || '执行失败')
    } finally {
      setOutputLoading(false)
    }
  }

  return (
    <div>
      <h2 style={{ marginTop: 0 }}>JS 脚本插件</h2>
      <p style={{ color: '#666', marginBottom: 16 }}>
        支持 .js 和 .ai00script 格式，使用 export default async function handle() 导出入口函数
      </p>
      <List
        grid={{ gutter: 16, xs: 1, sm: 2, md: 3, lg: 4 }}
        loading={loading}
        dataSource={plugins}
        renderItem={(item) => (
          <List.Item>
            <Card title={item.name}>
              <p style={{ minHeight: 40 }}>{item.description || '暂无描述'}</p>
              {isOperator && (
                <Button
                  type="primary"
                  icon={<PlayCircleOutlined />}
                  onClick={() => {
                    setSelectedPlugin(item)
                    form.resetFields()
                    setModalOpen(true)
                  }}
                >
                  运行
                </Button>
              )}
            </Card>
          </List.Item>
        )}
      />
      <Modal
        open={modalOpen}
        title={`运行插件 - ${selectedPlugin?.name}`}
        onCancel={() => setModalOpen(false)}
        onOk={() => form.submit()}
      >
        <Form form={form} layout="vertical" onFinish={handleRun}>
          <Form.Item name="args" label="参数 (JSON 格式)">
            <Input.TextArea rows={4} placeholder='{"key": "value"}' />
          </Form.Item>
        </Form>
      </Modal>
      <Modal
        open={outputOpen}
        title="执行结果"
        onCancel={() => setOutputOpen(false)}
        footer={[<Button key="close" onClick={() => setOutputOpen(false)}>关闭</Button>]}
        width={700}
      >
        <pre
          style={{
            whiteSpace: 'pre-wrap',
            wordBreak: 'break-all',
            background: '#f5f5f5',
            padding: 16,
            borderRadius: 4,
          }}
        >
          {outputLoading ? '执行中...' : output}
        </pre>
      </Modal>
    </div>
  )
}

export default Plugins

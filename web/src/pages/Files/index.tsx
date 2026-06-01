import React, { useEffect, useState, useCallback } from 'react'
import Editor from '@monaco-editor/react'
import {
  Card,
  Select,
  Tree,
  Table,
  Button,
  Modal,
  Input,
  Upload,
  Space,
  message,
  Popconfirm,
  Tooltip,
  Tabs,
} from 'antd'
import type { DataNode } from 'antd/es/tree'
import type { ColumnsType } from 'antd/es/table'
import {
  PlusOutlined,
  FolderAddOutlined,
  UploadOutlined,
  DeleteOutlined,
  EditOutlined,
  PlayCircleOutlined,
  ReloadOutlined,
  SaveOutlined,
} from '@ant-design/icons'
import { api } from '../../api/client'
import type { VHost, FileEntry } from '../../api/client'
import { useAuth } from '../../auth/AuthContext'

const { Option } = Select
const { TextArea } = Input

function basename(p: string): string {
  const i = p.lastIndexOf('/')
  return i < 0 ? p : p.substring(i + 1)
}

function joinPath(...parts: string[]): string {
  let result = ''
  for (const p of parts) {
    if (!p) continue
    if (!result || result === '/') {
      result = p.startsWith('/') ? p : '/' + p
    } else {
      result = result.replace(/\/$/, '') + (p.startsWith('/') ? p : '/' + p)
    }
  }
  return result || '/'
}

function isApiScript(name: string): boolean {
  return name.endsWith('.ais') || name.endsWith('.aise')
}
function isLibScript(name: string): boolean {
  return name.endsWith('.ailib') || name.endsWith('.ailibc')
}
function isAnyScript(name: string): boolean {
  return isApiScript(name) || isLibScript(name)
}

const Files: React.FC = () => {
  const { isOperator } = useAuth()

  const [vhosts, setVhosts] = useState<VHost[]>([])
  const [selectedVhost, setSelectedVhost] = useState<string | null>(null)
  const [treeData, setTreeData] = useState<DataNode[]>([])
  const [currentPath, setCurrentPath] = useState('/')
  const [files, setFiles] = useState<FileEntry[]>([])
  const [loading, setLoading] = useState(false)
  const [selectedRowKeys, setSelectedRowKeys] = useState<React.Key[]>([])

  const [editModalOpen, setEditModalOpen] = useState(false)
  const [editContent, setEditContent] = useState('')
  const [editPath, setEditPath] = useState('')
  const [editLoading, setEditLoading] = useState(false)
  const [compileLoading, setCompileLoading] = useState(false)
  const [compileOutput, setCompileOutput] = useState('')

  const [actionModalOpen, setActionModalOpen] = useState(false)
  const [actionModalType, setActionModalType] = useState<'newFile' | 'newDir' | 'rename'>('newFile')
  const [actionDefaultName, setActionDefaultName] = useState('')
  const [actionValue, setActionValue] = useState('')
  const [actionLoading, setActionLoading] = useState(false)
  const [newFileType, setNewFileType] = useState<'ais' | 'ailib' | 'other'>('ais')

  const [editTab, setEditTab] = useState<'code' | 'test'>('code')
  const [testMethod, setTestMethod] = useState('GET')
  const [testUrl, setTestUrl] = useState('')
  const [testHeaders, setTestHeaders] = useState('{\n  "Content-Type": "application/json"\n}')
  const [testBody, setTestBody] = useState('')
  const [testLoading, setTestLoading] = useState(false)
  const [testResult, setTestResult] = useState<{ status: number; headers: Record<string, string>; body: unknown } | null>(null)
  const [testError, setTestError] = useState('')
  const [savedTests, setSavedTests] = useState<Array<{ name: string; method: string; url: string; headers: string; body: string }>>([])

  const [annotation, setAnnotation] = useState<{
    name: string
    description: string | null
    methods: string[]
    params: Array<{ name: string; param_type: string; source: string; required: boolean; description: string | null; constraints?: { validators: Array<{ type: string; value?: unknown }>; sanitizers: Array<{ type: string; value?: unknown }> } }>
    version: string | null
  } | null>(null)
  const [annotationError, setAnnotationError] = useState('')
  const [annotationExpanded, setAnnotationExpanded] = useState(false)

  const fetchVHosts = useCallback(async () => {
    try {
      const res = await api.getVHosts()
      setVhosts(res)
      if (res.length > 0 && !selectedVhost) {
        setSelectedVhost(res[0].id)
      }
    } catch {
      message.error('获取虚拟主机列表失败')
    }
  }, [selectedVhost])

  useEffect(() => {
    fetchVHosts()
  }, [])

  const fetchFiles = useCallback(async () => {
    if (!selectedVhost) return
    setLoading(true)
    try {
      const res = await api.getFilesList(selectedVhost, currentPath)
      setFiles(res)
    } catch {
      message.error('获取文件列表失败')
    } finally {
      setLoading(false)
    }
  }, [selectedVhost, currentPath])

  useEffect(() => {
    if (selectedVhost) {
      fetchFiles()
    }
  }, [selectedVhost, currentPath, fetchFiles])

  const loadTreeChildren = useCallback(
    async (parentPath: string): Promise<DataNode[]> => {
      if (!selectedVhost) return []
      try {
        const entries = await api.getFilesList(selectedVhost, parentPath)
        const dirs = entries.filter((e) => e.is_dir)
        return dirs.map((d) => ({
          title: d.name,
          key: joinPath(parentPath, d.name),
          isLeaf: false,
        }))
      } catch {
        return []
      }
    },
    [selectedVhost]
  )

  const buildRootTree = useCallback(async () => {
    if (!selectedVhost) {
      setTreeData([])
      return
    }
    try {
      const children = await loadTreeChildren('/')
      setTreeData([
        {
          title: '/',
          key: '/',
          children: children.length > 0 ? children : undefined,
        },
      ])
    } catch {
      setTreeData([{ title: '/', key: '/' }])
    }
  }, [selectedVhost, loadTreeChildren])

  useEffect(() => {
    buildRootTree()
  }, [buildRootTree])

  const onLoadData = async (node: DataNode): Promise<void> => {
    if (node.children && node.children.length > 0) return
    const key = node.key as string
    const children = await loadTreeChildren(key)
    setTreeData((prev) => {
      const update = (nodes: DataNode[]): DataNode[] =>
        nodes.map((n) => {
          if (n.key === key) {
            return { ...n, children }
          }
          if (n.children) {
            return { ...n, children: update(n.children) }
          }
          return n
        })
      return update(prev)
    })
  }

  const handleTreeSelect = (selectedKeys: React.Key[]) => {
    if (selectedKeys.length > 0) {
      setCurrentPath(selectedKeys[0] as string)
      setSelectedRowKeys([])
    }
  }

  const handleVhostChange = (vhostId: string) => {
    setSelectedVhost(vhostId)
    setCurrentPath('/')
    setSelectedRowKeys([])
  }

  const refreshCurrentDir = () => {
    fetchFiles()
    buildRootTree()
    setSelectedRowKeys([])
  }

  const handleDelete = async (name: string) => {
    if (!selectedVhost) return
    const path = joinPath(currentPath, name)
    try {
      await api.deleteFile(selectedVhost, path)
      message.success('删除成功')
      refreshCurrentDir()
    } catch {
      message.error('删除失败')
    }
  }

  const handleBatchDelete = async () => {
    if (!selectedVhost || selectedRowKeys.length === 0) return
    try {
      for (const name of selectedRowKeys) {
        const path = joinPath(currentPath, name as string)
        await api.deleteFile(selectedVhost, path)
      }
      message.success('批量删除成功')
      refreshCurrentDir()
    } catch {
      message.error('删除失败')
    }
  }

  const openActionModal = (type: 'newFile' | 'newDir' | 'rename', defaultName?: string) => {
    setActionModalType(type)
    setActionDefaultName(defaultName || '')
    setActionValue(defaultName || '')
    setActionModalOpen(true)
  }

  const handleActionSubmit = async () => {
    if (!selectedVhost || !actionValue.trim()) return
    setActionLoading(true)
    try {
      if (actionModalType === 'newFile') {
        let content = ''
        if (newFileType === 'ais') {
          content = `/**
 * @name 新脚本
 * @description 脚本描述
 * @method GET
 */

export default async function handle() {
    return { message: "Hello" };
}
`
        } else if (newFileType === 'ailib') {
          content = `/**
 * @name 工具库
 * @description 库函数描述
 * @version 1.0.0
 */

export function helper() {
    return "helper result";
}
`
        }
        await api.writeFile(selectedVhost, joinPath(currentPath, actionValue), content)
        message.success('文件创建成功')
      } else if (actionModalType === 'newDir') {
        await api.createDir(selectedVhost, joinPath(currentPath, actionValue))
        message.success('目录创建成功')
      } else if (actionModalType === 'rename') {
        const oldPath = joinPath(currentPath, actionDefaultName)
        const newPath = joinPath(currentPath, actionValue)
        await api.renameFile(selectedVhost, oldPath, newPath)
        message.success('重命名成功')
      }
      setActionModalOpen(false)
      setActionValue('')
      refreshCurrentDir()
    } catch {
      message.error('操作失败')
    } finally {
      setActionLoading(false)
    }
  }

  const handleFileUpload = async (file: File) => {
    if (!selectedVhost) return
    try {
      await api.uploadFile(selectedVhost, currentPath, file)
      message.success('上传成功')
      refreshCurrentDir()
    } catch {
      message.error('上传失败')
    }
  }

  const handleDoubleClick = async (record: FileEntry) => {
    if (record.is_dir) {
      setCurrentPath(joinPath(currentPath, record.name))
      setSelectedRowKeys([])
      return
    }
    if (isAnyScript(record.name)) {
      if (!selectedVhost) return
      const path = joinPath(currentPath, record.name)
      setEditPath(path)
      setCompileOutput('')
      try {
        const res = await api.readFile(selectedVhost, path)
        setEditContent(res.content)
        const apiPath = '/' + path.replace(/^\//, '')
        setTestUrl(apiPath)
        setEditTab('code')
        setTestResult(null)
        setTestError('')
      } catch {
        setEditContent('')
        message.error('读取文件失败')
      }
      setEditModalOpen(true)
    }
  }

  const handleSaveFile = async () => {
    if (!selectedVhost) return
    setEditLoading(true)
    try {
      await api.writeFile(selectedVhost, editPath, editContent)
      message.success('保存成功')
    } catch {
      message.error('保存失败')
    } finally {
      setEditLoading(false)
    }
  }

  const handleCompile = async () => {
    if (!selectedVhost) return
    setCompileLoading(true)
    setCompileOutput('')
    try {
      const res = await api.compileScript(selectedVhost, editPath)
      setCompileOutput(JSON.stringify(res, null, 2))
      message.success('编译成功')
    } catch (err: any) {
      setCompileOutput(err?.response?.data?.message || '编译失败')
      message.error('编译失败')
    } finally {
      setCompileLoading(false)
    }
  }

  const handleTestScript = async () => {
    if (!selectedVhost) return
    setTestLoading(true)
    setTestResult(null)
    setTestError('')
    try {
      let parsedHeaders: Record<string, string> = {}
      try {
        parsedHeaders = JSON.parse(testHeaders)
      } catch {
        message.error('Headers 格式错误，请输入有效的 JSON')
        setTestLoading(false)
        return
      }
      let parsedBody: unknown = null
      if (testBody.trim()) {
        try {
          parsedBody = JSON.parse(testBody)
        } catch {
          message.error('Body 格式错误，请输入有效的 JSON')
          setTestLoading(false)
          return
        }
      }
      const res = await api.testScript(selectedVhost, testUrl, testMethod as 'GET' | 'POST' | 'PUT' | 'DELETE' | 'PATCH' | 'HEAD' | 'OPTIONS', parsedHeaders, parsedBody)
      setTestResult(res)
    } catch (err: any) {
      setTestError(err?.response?.data?.message || err?.message || '请求失败')
    } finally {
      setTestLoading(false)
    }
  }

  const parseAnnotationsForCurrentFile = async () => {
    if (!selectedVhost || !editPath) return
    try {
      const result = await api.parseAnnotations(selectedVhost, editPath)
      setAnnotation(result)
      setAnnotationError('')
    } catch (err: any) {
      setAnnotation(null)
      setAnnotationError(err?.response?.data?.message || '解析失败')
    }
  }

  useEffect(() => {
    if (editModalOpen && editPath && selectedVhost) {
      parseAnnotationsForCurrentFile()
    }
  }, [editModalOpen, editPath, selectedVhost])

  const parseAnnotationsFromContent = async (content: string) => {
    try {
      const result = await api.parseAnnotationsFromContent(content)
      setAnnotation(result)
      setAnnotationError('')
    } catch (err: any) {
      setAnnotation(null)
      setAnnotationError(err?.response?.data?.message || '解析失败')
    }
  }

  useEffect(() => {
    if (!editContent.trimStart().startsWith('/**')) {
      if (annotation) {
        setAnnotation(null)
        setAnnotationError('')
      }
      return
    }
    const timer = setTimeout(() => {
      parseAnnotationsFromContent(editContent)
    }, 500)
    return () => clearTimeout(timer)
  }, [editContent])

  const loadSavedTests = () => {
    try {
      const stored = localStorage.getItem('api_test_cases')
      if (stored) {
        setSavedTests(JSON.parse(stored))
      }
    } catch { /* ignore */ }
  }

  useEffect(() => {
    loadSavedTests()
  }, [])

  const saveTestCase = () => {
    const name = window.prompt('测试用例名称：')
    if (!name) return
    const newTest = { name, method: testMethod, url: testUrl, headers: testHeaders, body: testBody }
    const updated = [...savedTests, newTest]
    setSavedTests(updated)
    localStorage.setItem('api_test_cases', JSON.stringify(updated))
    message.success('测试用例已保存')
  }

  const loadTestCase = (test: { name: string; method: string; url: string; headers: string; body: string }) => {
    setTestMethod(test.method)
    setTestUrl(test.url)
    setTestHeaders(test.headers)
    setTestBody(test.body)
    message.success(`已加载测试用例: ${test.name}`)
  }

  const deleteTestCase = (index: number) => {
    const updated = savedTests.filter((_, i) => i !== index)
    setSavedTests(updated)
    localStorage.setItem('api_test_cases', JSON.stringify(updated))
  }

  const formatSize = (bytes: number): string => {
    if (bytes === 0) return '0 B'
    const units = ['B', 'KB', 'MB', 'GB']
    const i = Math.floor(Math.log(bytes) / Math.log(1024))
    return (bytes / Math.pow(1024, i)).toFixed(i === 0 ? 0 : 1) + ' ' + units[i]
  }

  const columns: ColumnsType<FileEntry> = [
    {
      title: '文件名',
      dataIndex: 'name',
      key: 'name',
      sorter: (a, b) => a.name.localeCompare(b.name),
      render: (name: string, record: FileEntry) => (
        <span
          style={{
            cursor: record.is_dir ? 'pointer' : isAnyScript(name) ? 'pointer' : 'default',
            color: record.is_dir ? '#1890ff' : isApiScript(name) ? '#722ed1' : isLibScript(name) ? '#1890ff' : 'inherit',
          }}
        >
          {record.is_dir ? '📁 ' : '📄 '}
          {name}
        </span>
      ),
      onCell: (record: FileEntry) => ({
        onDoubleClick: () => handleDoubleClick(record),
      }),
    },
    {
      title: '大小',
      dataIndex: 'size',
      key: 'size',
      width: 120,
      sorter: (a, b) => a.size - b.size,
      render: (_: number, record: FileEntry) => (record.is_dir ? '-' : formatSize(record.size)),
    },
    {
      title: '修改时间',
      dataIndex: 'modified',
      key: 'modified',
      width: 180,
      sorter: (a, b) => new Date(a.modified).getTime() - new Date(b.modified).getTime(),
    },
    {
      title: '类型',
      key: 'type',
      width: 100,
      render: (_: unknown, record: FileEntry) =>
        record.is_dir ? '目录' : isApiScript(record.name) ? 'API 脚本' : isLibScript(record.name) ? '库脚本' : '文件',
    },
    {
      title: '操作',
      key: 'actions',
      width: 160,
      render: (_: unknown, record: FileEntry) => (
        <Space size="small">
          {isOperator && (
            <>
              <Tooltip title="重命名">
                <Button
                  type="link"
                  size="small"
                  icon={<EditOutlined />}
                  onClick={() => openActionModal('rename', record.name)}
                />
              </Tooltip>
              <Popconfirm
                title="确认删除？"
                onConfirm={() => handleDelete(record.name)}
              >
                <Button type="link" size="small" danger icon={<DeleteOutlined />} />
              </Popconfirm>
            </>
          )}
        </Space>
      ),
    },
  ]

  const getActionTitle = () => {
    switch (actionModalType) {
      case 'newFile':
        return '新建文件'
      case 'newDir':
        return '新建目录'
      case 'rename':
        return '重命名'
    }
  }

  const getActionLabel = () => {
    switch (actionModalType) {
      case 'newFile':
        return '文件名'
      case 'newDir':
        return '目录名'
      case 'rename':
        return '新名称'
    }
  }

  return (
    <div>
      <h2 style={{ marginTop: 0 }}>文件管理</h2>

      <div style={{ marginBottom: 16 }}>
        <Space>
          <span>虚拟主机：</span>
          <Select
            value={selectedVhost}
            onChange={handleVhostChange}
            style={{ width: 240 }}
            placeholder="选择虚拟主机"
          >
            {vhosts.map((v) => (
              <Option key={v.id} value={v.id}>
                {v.name}
              </Option>
            ))}
          </Select>
          <Button icon={<ReloadOutlined />} onClick={refreshCurrentDir}>
            刷新
          </Button>
        </Space>
      </div>

      <div style={{ display: 'flex', gap: 16 }}>
        <Card
          title="目录树"
          size="small"
          style={{ width: 260, flexShrink: 0 }}
          bodyStyle={{ padding: 8, maxHeight: 500, overflow: 'auto' }}
        >
          {selectedVhost ? (
            <Tree.DirectoryTree
              treeData={treeData}
              loadData={onLoadData}
              selectedKeys={[currentPath]}
              onSelect={handleTreeSelect}
              style={{ fontSize: 13 }}
            />
          ) : (
            <p style={{ color: '#999', textAlign: 'center', marginTop: 20 }}>
              请选择虚拟主机
            </p>
          )}
        </Card>

        <Card
          title={
            <Space>
              <span>文件列表 — {currentPath}</span>
              {selectedRowKeys.length > 0 && (
                <span style={{ fontWeight: 'normal', color: '#1890ff' }}>
                  已选 {selectedRowKeys.length} 项
                </span>
              )}
            </Space>
          }
          size="small"
          style={{ flex: 1 }}
          extra={
            isOperator && (
              <Space>
                <Button
                  icon={<PlusOutlined />}
                  size="small"
                  onClick={() => openActionModal('newFile')}
                >
                  新建文件
                </Button>
                <Button
                  icon={<FolderAddOutlined />}
                  size="small"
                  onClick={() => openActionModal('newDir')}
                >
                  新建目录
                </Button>
                <Upload
                  showUploadList={false}
                  beforeUpload={(file) => {
                    handleFileUpload(file)
                    return false
                  }}
                >
                  <Button icon={<UploadOutlined />} size="small">
                    上传文件
                  </Button>
                </Upload>
                {selectedRowKeys.length > 0 && (
                  <Popconfirm title="确认批量删除？" onConfirm={handleBatchDelete}>
                    <Button icon={<DeleteOutlined />} size="small" danger>
                      删除选中
                    </Button>
                  </Popconfirm>
                )}
              </Space>
            )
          }
        >
          <Table
            rowKey="name"
            columns={columns}
            dataSource={files}
            loading={loading}
            size="small"
            pagination={false}
            rowSelection={
              isOperator
                ? {
                    selectedRowKeys,
                    onChange: (keys) => setSelectedRowKeys(keys),
                    getCheckboxProps: (record: FileEntry) => ({
                      name: record.name,
                    }),
                  }
                : undefined
            }
            onRow={(record) => ({
              onDoubleClick: () => handleDoubleClick(record),
            })}
          />
        </Card>
      </div>

      <Modal
        title={`编辑脚本 — ${basename(editPath)}`}
        open={editModalOpen}
        onCancel={() => setEditModalOpen(false)}
        width={900}
        footer={
          <Space>
            <Button onClick={() => setEditModalOpen(false)}>关闭</Button>
            {isOperator && editTab === 'code' && (
              <>
                <Button
                  type="primary"
                  icon={<SaveOutlined />}
                  loading={editLoading}
                  onClick={handleSaveFile}
                >
                  保存
                </Button>
                <Button
                  icon={<PlayCircleOutlined />}
                  loading={compileLoading}
                  onClick={handleCompile}
                >
                  编译
                </Button>
              </>
            )}
          </Space>
        }
      >
        <Tabs
          activeKey={editTab}
          onChange={(key) => setEditTab(key as 'code' | 'test')}
          items={[
            {
              key: 'code',
              label: '代码编辑',
              children: (
                <div>
                  <Editor
                    height="500px"
                    language="javascript"
                    theme="vs-dark"
                    value={editContent}
                    onChange={(value) => setEditContent(value || '')}
                    options={{
                      minimap: { enabled: false },
                      fontSize: 13,
                      readOnly: !isOperator,
                      automaticLayout: true,
                      scrollBeyondLastLine: false,
                      wordWrap: 'on',
                    }}
                  />
                  {compileOutput && (
                    <pre
                      style={{
                        marginTop: 12,
                        whiteSpace: 'pre-wrap',
                        wordBreak: 'break-all',
                        background: '#f5f5f5',
                        padding: 12,
                        borderRadius: 4,
                        maxHeight: 200,
                        overflow: 'auto',
                        fontSize: 12,
                      }}
                    >
                      {compileOutput}
                    </pre>
                  )}
                </div>
              ),
            },
            {
              key: 'test',
              label: 'API 测试',
              children: (
                <div style={{ display: 'flex', gap: 16 }}>
                  <div style={{ flex: 1 }}>
                    <div style={{ marginBottom: 12 }}>
                      <Space>
                        <Select
                          value={testMethod}
                          onChange={setTestMethod}
                          style={{ width: 120 }}
                        >
                          {['GET', 'POST', 'PUT', 'DELETE', 'PATCH', 'HEAD', 'OPTIONS'].map((m) => (
                            <Option key={m} value={m}>{m}</Option>
                          ))}
                        </Select>
                        <Input
                          value={testUrl}
                          onChange={(e) => setTestUrl(e.target.value)}
                          placeholder="/api/user"
                          style={{ width: 300 }}
                        />
                        <Button
                          type="primary"
                          icon={<PlayCircleOutlined />}
                          loading={testLoading}
                          onClick={handleTestScript}
                        >
                          发送
                        </Button>
                      </Space>
                    </div>
                    <div style={{ marginBottom: 8 }}>
                      <span style={{ fontSize: 12, color: '#666' }}>Headers (JSON):</span>
                      <TextArea
                        value={testHeaders}
                        onChange={(e) => setTestHeaders(e.target.value)}
                        rows={3}
                        style={{ fontFamily: 'monospace', fontSize: 12, marginTop: 4 }}
                      />
                    </div>
                    {['POST', 'PUT', 'PATCH'].includes(testMethod) && (
                      <div style={{ marginBottom: 8 }}>
                        <span style={{ fontSize: 12, color: '#666' }}>Body (JSON):</span>
                        <TextArea
                          value={testBody}
                          onChange={(e) => setTestBody(e.target.value)}
                          rows={6}
                          style={{ fontFamily: 'monospace', fontSize: 12, marginTop: 4 }}
                        />
                      </div>
                    )}
                    <Space style={{ marginBottom: 12 }}>
                      <Button size="small" onClick={saveTestCase}>保存测试用例</Button>
                      {savedTests.length > 0 && (
                        <Select
                          size="small"
                          placeholder="加载测试用例"
                          style={{ width: 200 }}
                          value={undefined}
                          onChange={(_, option) => {
                            const idx = (option as { key: number }).key
                            loadTestCase(savedTests[idx])
                          }}
                          options={savedTests.map((t, i) => ({
                            key: i,
                            value: t.name,
                            label: (
                              <Space>
                                <span>{t.name}</span>
                                <Button
                                  type="link"
                                  size="small"
                                  danger
                                  onClick={(e) => {
                                    e.stopPropagation()
                                    deleteTestCase(i)
                                  }}
                                >
                                  删除
                                </Button>
                              </Space>
                            ),
                          }))}
                        />
                      )}
                    </Space>
                  </div>
                  <div style={{ flex: 1, borderLeft: '1px solid #f0f0f0', paddingLeft: 16 }}>
                    <h4 style={{ marginTop: 0 }}>响应结果</h4>
                    {testResult && (
                      <div>
                        <div style={{ marginBottom: 8 }}>
                          <span style={{ fontWeight: 'bold' }}>状态码: </span>
                          <span style={{ color: testResult.status >= 200 && testResult.status < 300 ? '#52c41a' : '#ff4d4f' }}>
                            {testResult.status}
                          </span>
                        </div>
                        {testResult.headers && Object.keys(testResult.headers).length > 0 && (
                          <div style={{ marginBottom: 8 }}>
                            <span style={{ fontWeight: 'bold' }}>Headers:</span>
                            <pre style={{
                              background: '#f5f5f5',
                              padding: 8,
                              borderRadius: 4,
                              fontSize: 11,
                              maxHeight: 100,
                              overflow: 'auto',
                              whiteSpace: 'pre-wrap',
                              wordBreak: 'break-all',
                            }}>
                              {JSON.stringify(testResult.headers, null, 2)}
                            </pre>
                          </div>
                        )}
                        <div>
                          <span style={{ fontWeight: 'bold' }}>Body:</span>
                          <pre style={{
                            background: '#f5f5f5',
                            padding: 8,
                            borderRadius: 4,
                            fontSize: 11,
                            maxHeight: 300,
                            overflow: 'auto',
                            whiteSpace: 'pre-wrap',
                            wordBreak: 'break-all',
                          }}>
                            {typeof testResult.body === 'string' ? testResult.body : JSON.stringify(testResult.body, null, 2)}
                          </pre>
                        </div>
                      </div>
                    )}
                    {testError && (
                      <pre style={{
                        color: '#ff4d4f',
                        background: '#fff2f0',
                        padding: 8,
                        borderRadius: 4,
                        fontSize: 11,
                        whiteSpace: 'pre-wrap',
                        wordBreak: 'break-all',
                      }}>
                        {testError}
                      </pre>
                    )}
                    {!testResult && !testError && (
                      <p style={{ color: '#999' }}>点击"发送"测试脚本</p>
                    )}
                  </div>
                </div>
              ),
            },
          ]}
        />
        <div style={{
          marginTop: 12,
          padding: '8px 12px',
          borderRadius: 4,
          border: '1px solid #f0f0f0',
          fontSize: 13,
        }}>
          {annotation && (
            <div>
              <div
                style={{ display: 'flex', alignItems: 'center', gap: 12, cursor: 'pointer' }}
                onClick={() => setAnnotationExpanded(!annotationExpanded)}
              >
                <span style={{ fontWeight: 'bold', color: '#52c41a' }}>✅ 注解有效</span>
                <span>名称: <strong>{annotation.name}</strong></span>
                {annotation.methods && annotation.methods.length > 0 && (
                  <span>方法: <strong>{annotation.methods.join(', ')}</strong></span>
                )}
                {annotation.version && <span>版本: <strong>{annotation.version}</strong></span>}
                <span style={{ color: '#999', marginLeft: 'auto', fontSize: 11 }}>
                  {annotationExpanded ? '收起 ▲' : '展开 ▼'}
                </span>
              </div>
              {annotationExpanded && (
                <div style={{ marginTop: 8, borderTop: '1px solid #f0f0f0', paddingTop: 8 }}>
                  {annotation.description && (
                    <div style={{ marginBottom: 8, color: '#666' }}>
                      {annotation.description}
                    </div>
                  )}
                  {annotation.params.length > 0 && (
                    <div>
                      <div style={{ fontWeight: 'bold', marginBottom: 4 }}>参数列表：</div>
                      <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 12 }}>
                        <thead>
                          <tr style={{ background: '#fafafa' }}>
                            <th style={{ border: '1px solid #f0f0f0', padding: '4px 8px', textAlign: 'left' }}>名称</th>
                            <th style={{ border: '1px solid #f0f0f0', padding: '4px 8px', textAlign: 'left' }}>类型</th>
                            <th style={{ border: '1px solid #f0f0f0', padding: '4px 8px', textAlign: 'left' }}>来源</th>
                            <th style={{ border: '1px solid #f0f0f0', padding: '4px 8px', textAlign: 'center' }}>必填</th>
                            <th style={{ border: '1px solid #f0f0f0', padding: '4px 8px', textAlign: 'left' }}>描述</th>
                            <th style={{ border: '1px solid #f0f0f0', padding: '4px 8px', textAlign: 'left' }}>约束</th>
                          </tr>
                        </thead>
                        <tbody>
                          {annotation.params.map((p, idx) => (
                            <tr key={idx}>
                              <td style={{ border: '1px solid #f0f0f0', padding: '4px 8px' }}><strong>{p.name}</strong></td>
                              <td style={{ border: '1px solid #f0f0f0', padding: '4px 8px' }}>{p.param_type}</td>
                              <td style={{ border: '1px solid #f0f0f0', padding: '4px 8px' }}>{p.source}</td>
                              <td style={{ border: '1px solid #f0f0f0', padding: '4px 8px', textAlign: 'center' }}>
                                {p.required ? <span style={{ color: '#ff4d4f' }}>是</span> : '否'}
                              </td>
                              <td style={{ border: '1px solid #f0f0f0', padding: '4px 8px', color: '#666' }}>{p.description || '-'}</td>
                              <td style={{ border: '1px solid #f0f0f0', padding: '4px 8px' }}>
                                {p.constraints && (
                                  <Space size={4} wrap>
                                    {p.constraints.sanitizers?.map((s, si) => (
                                      <span key={`s-${si}`} style={{
                                        background: '#e6f7ff',
                                        border: '1px solid #91d5ff',
                                        borderRadius: 2,
                                        padding: '0 4px',
                                        fontSize: 11,
                                      }}>
                                        {s.type}{s.value !== undefined ? `:${JSON.stringify(s.value)}` : ''}
                                      </span>
                                    ))}
                                    {p.constraints.validators?.map((v, vi) => (
                                      <span key={`v-${vi}`} style={{
                                        background: '#fff7e6',
                                        border: '1px solid #ffd591',
                                        borderRadius: 2,
                                        padding: '0 4px',
                                        fontSize: 11,
                                      }}>
                                        {v.type}{v.value !== undefined ? `:${JSON.stringify(v.value)}` : ''}
                                      </span>
                                    ))}
                                  </Space>
                                ) || '-'}
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}
                  {annotation.params.length === 0 && (
                    <div style={{ color: '#999' }}>无参数定义</div>
                  )}
                </div>
              )}
            </div>
          )}
          {annotationError && (
            <span style={{ color: '#ff4d4f', fontWeight: 'bold' }}>❌ {annotationError}</span>
          )}
          {!annotation && !annotationError && (
            <span style={{ color: '#999' }}>未检测到注解块</span>
          )}
        </div>
      </Modal>

      <Modal
        title={getActionTitle()}
        open={actionModalOpen}
        onCancel={() => {
          setActionModalOpen(false)
          setActionValue('')
        }}
        onOk={handleActionSubmit}
        confirmLoading={actionLoading}
      >
        <div style={{ marginBottom: 8 }}>
          <span style={{ color: '#666' }}>位置：{currentPath}</span>
        </div>
        {actionModalType === 'newFile' && (
          <div style={{ marginBottom: 8 }}>
            <span style={{ color: '#666', marginRight: 8 }}>类型：</span>
            <Select
              value={newFileType}
              onChange={(v) => setNewFileType(v as 'ais' | 'ailib' | 'other')}
              style={{ width: 200 }}
            >
              <Option value="ais">API 脚本 (.ais)</Option>
              <Option value="ailib">库脚本 (.ailib)</Option>
              <Option value="other">空白文件</Option>
            </Select>
          </div>
        )}
        <Input
          placeholder={getActionLabel()}
          value={actionValue}
          onChange={(e) => setActionValue(e.target.value)}
          onPressEnter={handleActionSubmit}
        />
      </Modal>
    </div>
  )
}

export default Files
import React, { useEffect, useState, useRef } from 'react'
import { Row, Col, Card, Statistic, Spin } from 'antd'
import {
  DesktopOutlined,
  ClockCircleOutlined,
  CloudServerOutlined,
  ApiOutlined,
} from '@ant-design/icons'
import {
  AreaChart,
  Area,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ResponsiveContainer,
} from 'recharts'
import { api } from '../../api/client'
import type { SystemInfo, SystemMetrics } from '../../api/client'

const formatBytes = (bytes: number): string => {
  if (bytes === 0) return '0 B'
  const k = 1024
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.floor(Math.log(bytes) / Math.log(k))
  return `${(bytes / Math.pow(k, i)).toFixed(2)} ${sizes[i]}`
}

const getUsageColor = (percent: number): string => {
  if (percent >= 90) return '#ff4d4f'
  if (percent >= 70) return '#faad14'
  return '#1677ff'
}

interface CircleProgressProps {
  percent: number
  size?: number
  strokeWidth?: number
  color?: string
  label?: string
}

const CircleProgress: React.FC<CircleProgressProps> = ({
  percent,
  size = 180,
  strokeWidth = 10,
  color,
  label,
}) => {
  const r = (size - strokeWidth) / 2
  const c = 2 * Math.PI * r
  const offset = c - (Math.min(percent, 100) / 100) * c
  const strokeColor = color || getUsageColor(percent)

  return (
    <div style={{ display: 'inline-block', position: 'relative', width: size, height: size }}>
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke="#f0f0f0"
          strokeWidth={strokeWidth}
        />
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke={strokeColor}
          strokeWidth={strokeWidth}
          strokeLinecap="round"
          strokeDasharray={`${c} ${c}`}
          strokeDashoffset={offset}
          transform={`rotate(-90 ${size / 2} ${size / 2})`}
          style={{ transition: 'stroke-dashoffset 0.6s ease' }}
        />
      </svg>
      <div
        style={{
          position: 'absolute',
          inset: 0,
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <div>
          <span style={{ fontSize: 28, fontWeight: 700, color: '#333' }}>
            {percent.toFixed(1)}
          </span>
          <span style={{ fontSize: 14, color: '#999' }}>%</span>
        </div>
        {label && (
          <div style={{ fontSize: 12, color: '#999', marginTop: 2 }}>{label}</div>
        )}
      </div>
    </div>
  )
}

const Dashboard: React.FC = () => {
  const [info, setInfo] = useState<SystemInfo | null>(null)
  const [metricsHistory, setMetricsHistory] = useState<(SystemMetrics & { time: string })[]>([])
  const [latest, setLatest] = useState<SystemMetrics | null>(null)
  const [loading, setLoading] = useState(true)
  const wsRef = useRef<WebSocket | null>(null)

  useEffect(() => {
    api.getSystemInfo().then(setInfo).catch(() => {})
    api
      .getSystemMetrics()
      .then((metrics) => {
        if (Array.isArray(metrics) && metrics.length > 0) {
          const last = metrics[metrics.length - 1]
          setLatest(last)
          const history = metrics.slice(-30).map((m) => ({
            ...m,
            time: new Date(m.timestamp * 1000).toLocaleTimeString(),
          }))
          setMetricsHistory(history)
        }
        setLoading(false)
      })
      .catch(() => setLoading(false))
  }, [])

  useEffect(() => {
    const token = localStorage.getItem('access_token')
    if (!token) return
    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
    const wsUrl = `${protocol}//${window.location.host}/api/ws?token=${token}`
    const ws = new WebSocket(wsUrl)

    ws.onmessage = (event) => {
      try {
        const data: SystemMetrics = JSON.parse(event.data)
        setLatest(data)
        setMetricsHistory((prev) => {
          const next = [
            ...prev,
            { ...data, time: new Date(data.timestamp * 1000).toLocaleTimeString() },
          ]
          if (next.length > 60) next.shift()
          return next
        })
      } catch {
        // ignore
      }
    }

    wsRef.current = ws
    return () => ws.close()
  }, [])

  useEffect(() => {
    const interval = setInterval(() => {
      api
        .getSystemMetrics()
        .then((metrics) => {
          if (Array.isArray(metrics) && metrics.length > 0) {
            const last = metrics[metrics.length - 1]
            setLatest(last)
            setMetricsHistory((prev) => {
              const next = [
                ...prev,
                { ...last, time: new Date(last.timestamp * 1000).toLocaleTimeString() },
              ]
              if (next.length > 60) next.shift()
              return next
            })
          }
        })
        .catch(() => {})
    }, 5000)
    return () => clearInterval(interval)
  }, [])

  const formatUptime = (seconds: number) => {
    const d = Math.floor(seconds / 86400)
    const h = Math.floor((seconds % 86400) / 3600)
    const m = Math.floor((seconds % 3600) / 60)
    if (d > 0) return `${d}天 ${h}时 ${m}分`
    return `${h}时 ${m}分`
  }

  const cpuPercent = latest ? Math.round(latest.cpu_percent * 10) / 10 : 0
  const memPercent = latest && latest.memory_total > 0
    ? Math.round((latest.memory_used / latest.memory_total) * 1000) / 10
    : 0
  const diskPercent = latest && latest.disk_total > 0
    ? Math.round((latest.disk_used / latest.disk_total) * 1000) / 10
    : 0

  return (
    <Spin spinning={loading}>
      <div style={{ padding: '0 0 16px' }}>
        <Row gutter={[16, 16]} justify="center">
          <Col xs={24} sm={8}>
            <Card style={{ textAlign: 'center' }} styles={{ body: { padding: '32px 24px' } }}>
              <div style={{ fontSize: 16, fontWeight: 600, marginBottom: 16, color: '#666' }}>
                CPU 使用率
              </div>
              <CircleProgress percent={cpuPercent} />
              <div style={{ marginTop: 12, fontSize: 13, color: '#999' }}>
                {info?.cpu_brand || `${info?.cpu_count || 0} 核 CPU`}
              </div>
            </Card>
          </Col>
          <Col xs={24} sm={8}>
            <Card style={{ textAlign: 'center' }} styles={{ body: { padding: '32px 24px' } }}>
              <div style={{ fontSize: 16, fontWeight: 600, marginBottom: 16, color: '#666' }}>
                内存使用率
              </div>
              <CircleProgress percent={memPercent} />
              <div style={{ marginTop: 12, fontSize: 13, color: '#999' }}>
                {latest
                  ? `${formatBytes(latest.memory_used)} / ${formatBytes(latest.memory_total)}`
                  : '-'}
              </div>
            </Card>
          </Col>
          <Col xs={24} sm={8}>
            <Card style={{ textAlign: 'center' }} styles={{ body: { padding: '32px 24px' } }}>
              <div style={{ fontSize: 16, fontWeight: 600, marginBottom: 16, color: '#666' }}>
                磁盘使用率
              </div>
              <CircleProgress percent={diskPercent} />
              <div style={{ marginTop: 12, fontSize: 13, color: '#999' }}>
                {latest
                  ? `${formatBytes(latest.disk_used)} / ${formatBytes(latest.disk_total)}`
                  : '-'}
              </div>
            </Card>
          </Col>
        </Row>

        <Row gutter={[16, 16]} style={{ marginTop: 16 }}>
          <Col xs={12} sm={6}>
            <Card>
              <Statistic
                title="主机名"
                value={info?.hostname || '-'}
                prefix={<DesktopOutlined />}
              />
            </Card>
          </Col>
          <Col xs={12} sm={6}>
            <Card>
              <Statistic
                title="操作系统"
                value={info ? `${info.os} ${info.os_version}` : '-'}
                prefix={<CloudServerOutlined />}
              />
            </Card>
          </Col>
          <Col xs={12} sm={6}>
            <Card>
              <Statistic
                title="CPU 核心"
                value={info?.cpu_count || 0}
                suffix="核"
                prefix={<ApiOutlined />}
              />
            </Card>
          </Col>
          <Col xs={12} sm={6}>
            <Card>
              <Statistic
                title="运行时间"
                value={info ? formatUptime(info.uptime) : '-'}
                prefix={<ClockCircleOutlined />}
              />
            </Card>
          </Col>
        </Row>

        <Row gutter={[16, 16]} style={{ marginTop: 16 }}>
          <Col xs={24} lg={8}>
            <Card title="CPU 使用率趋势" size="small">
              <ResponsiveContainer width="100%" height={220}>
                <AreaChart data={metricsHistory}>
                  <CartesianGrid strokeDasharray="3 3" />
                  <XAxis dataKey="time" fontSize={11} />
                  <YAxis domain={[0, 100]} unit="%" fontSize={11} />
                  <Tooltip formatter={(value: any) => [`${value}%`, 'CPU']} />
                  <Area
                    type="monotone"
                    dataKey="cpu_percent"
                    stroke="#1677ff"
                    fill="#1677ff"
                    fillOpacity={0.15}
                    name="CPU"
                    isAnimationActive={false}
                  />
                </AreaChart>
              </ResponsiveContainer>
            </Card>
          </Col>
          <Col xs={24} lg={8}>
            <Card title="内存使用趋势" size="small">
              <ResponsiveContainer width="100%" height={220}>
                <AreaChart data={metricsHistory}>
                  <CartesianGrid strokeDasharray="3 3" />
                  <XAxis dataKey="time" fontSize={11} />
                  <YAxis
                    domain={[0, 'dataMax']}
                    tickFormatter={(v) => `${(v / 1024 / 1024 / 1024).toFixed(1)}G`}
                    fontSize={11}
                  />
                  <Tooltip formatter={(value: any) => [formatBytes(value), '']} />
                  <Area
                    type="monotone"
                    dataKey="memory_used"
                    stroke="#52c41a"
                    fill="#52c41a"
                    fillOpacity={0.15}
                    name="已用"
                    isAnimationActive={false}
                  />
                  <Area
                    type="monotone"
                    dataKey="memory_total"
                    stroke="#d9d9d9"
                    fill="none"
                    name="总量"
                    isAnimationActive={false}
                  />
                </AreaChart>
              </ResponsiveContainer>
            </Card>
          </Col>
          <Col xs={24} lg={8}>
            <Card title="磁盘使用趋势" size="small">
              <ResponsiveContainer width="100%" height={220}>
                <AreaChart data={metricsHistory}>
                  <CartesianGrid strokeDasharray="3 3" />
                  <XAxis dataKey="time" fontSize={11} />
                  <YAxis
                    domain={[0, 'dataMax']}
                    tickFormatter={(v) => `${(v / 1024 / 1024 / 1024).toFixed(1)}G`}
                    fontSize={11}
                  />
                  <Tooltip formatter={(value: any) => [formatBytes(value), '']} />
                  <Area
                    type="monotone"
                    dataKey="disk_used"
                    stroke="#faad14"
                    fill="#faad14"
                    fillOpacity={0.15}
                    name="已用"
                    isAnimationActive={false}
                  />
                  <Area
                    type="monotone"
                    dataKey="disk_total"
                    stroke="#d9d9d9"
                    fill="none"
                    name="总量"
                    isAnimationActive={false}
                  />
                </AreaChart>
              </ResponsiveContainer>
            </Card>
          </Col>
        </Row>
      </div>
    </Spin>
  )
}

export default Dashboard

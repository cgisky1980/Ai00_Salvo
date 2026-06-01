import axios from 'axios'
import type { AxiosInstance, AxiosError } from 'axios'

const API_BASE_URL = ''

export interface LoginRequest {
  username: string
  password: string
}

export interface LoginResponse {
  access_token: string
  refresh_token: string
}

export interface RefreshResponse {
  access_token: string
}

export interface SystemInfo {
  hostname: string
  os: string
  os_version: string
  cpu_count: number
  cpu_brand: string
  total_memory: number
  used_memory: number
  total_disk: number
  used_disk: number
  uptime: number
}

export interface SystemMetrics {
  cpu_percent: number
  memory_used: number
  memory_total: number
  disk_used: number
  disk_total: number
  network_rx: number
  network_tx: number
  timestamp: number
}

export interface ProcessItem {
  id: string
  name: string
  pid: number
  status: string
  cpu: number
  memory: number
  start_time: string
}

export interface StartProcessRequest {
  command: string
  args?: string[]
  name: string
}

export interface VHost {
  id: string
  name: string
  server_name: string[]
  listen: number
  root: string
  proxy_enabled: boolean
  ssl_enabled: boolean
  acme: boolean
  acme_email?: string
  ssl_issuer?: string
  status: string
}

export interface CreateVHostRequest {
  name: string
  server_name: string[]
  listen: number
  root?: string
  proxy_enabled: boolean
  upstream?: string
  ssl_enabled: boolean
  acme_email?: string
  auto_ssl?: boolean
  force_https?: boolean
}

export interface ApplySslRequest {
  email?: string
}

export interface SslStatus {
  enabled: boolean
  issued: boolean
  issuer?: string
  domains: string[]
  not_before?: string
  not_after?: string
  days_remaining?: number
}

export interface VHostLogs {
  lines: string[]
  total: number
}

export interface Plugin {
  name: string
  description: string
}

export interface RunPluginRequest {
  name: string
  args?: Record<string, unknown>
}

export interface User {
  id: string
  username: string
  role: string
}

export interface FileEntry {
  name: string
  is_dir: boolean
  size: number
  modified: string
}

export interface FileContent {
  content: string
  size: number
  modified: string
}

let refreshPromise: Promise<string> | null = null

const client: AxiosInstance = axios.create({
  baseURL: API_BASE_URL,
  headers: {
    'Content-Type': 'application/json',
  },
})

client.interceptors.request.use((config) => {
  const token = localStorage.getItem('access_token')
  if (token && config.headers) {
    config.headers.Authorization = `Bearer ${token}`
  }
  return config
})

client.interceptors.response.use(
  (response) => response,
  async (error: AxiosError) => {
    const originalRequest = error.config as any
    if (error.response?.status === 401 && originalRequest && !originalRequest._retry) {
      originalRequest._retry = true
      const refreshToken = localStorage.getItem('refresh_token')
      if (!refreshToken) {
        window.location.href = '/login'
        return Promise.reject(error)
      }
      try {
        if (!refreshPromise) {
          refreshPromise = apiRefresh(refreshToken)
            .then((res) => {
              localStorage.setItem('access_token', res.access_token)
              return res.access_token
            })
            .finally(() => {
              refreshPromise = null
            })
        }
        const newToken = await refreshPromise
        originalRequest.headers.Authorization = `Bearer ${newToken}`
        return client(originalRequest)
      } catch (refreshError) {
        localStorage.removeItem('access_token')
        localStorage.removeItem('refresh_token')
        window.location.href = '/login'
        return Promise.reject(refreshError)
      }
    }
    return Promise.reject(error)
  }
)

async function apiRefresh(refreshToken: string): Promise<RefreshResponse> {
  const res = await axios.post<RefreshResponse>(`${API_BASE_URL}/api/auth/refresh`, {
    refresh_token: refreshToken,
  })
  return res.data
}

export const api = {
  login: (data: LoginRequest) =>
    client.post<LoginResponse>('/api/auth/login', data).then((r) => r.data),
  logout: () => client.post('/api/auth/logout').then((r) => r.data),
  refresh: apiRefresh,

  getSystemInfo: () => client.get<SystemInfo>('/api/system/info').then((r) => r.data),
  getSystemMetrics: () => client.get<SystemMetrics[]>('/api/system/metrics').then((r) => r.data),

  getProcesses: () => client.get<ProcessItem[]>('/api/processes').then((r) => r.data),
  startProcess: (data: StartProcessRequest) =>
    client.post<ProcessItem>('/api/processes/start', data).then((r) => r.data),
  stopProcess: (id: string) => client.post(`/api/processes/${id}/stop`).then((r) => r.data),
  deleteProcess: (id: string) => client.delete(`/api/processes/${id}`).then((r) => r.data),
  getProcessLogs: (id: string) => client.get<string>(`/api/processes/${id}/logs`).then((r) => r.data),

  getVHosts: () => client.get<VHost[]>('/api/vhosts').then((r) => r.data),
  createVHost: (data: CreateVHostRequest) =>
    client.post<VHost>('/api/vhosts', data).then((r) => r.data),
  updateVHost: (id: string, data: Partial<CreateVHostRequest>) =>
    client.put<VHost>(`/api/vhosts/${id}`, data).then((r) => r.data),
  deleteVHost: (id: string) => client.delete(`/api/vhosts/${id}`).then((r) => r.data),
  applyVHostSSL: (id: string, data: ApplySslRequest) =>
    client.post(`/api/vhosts/${id}/ssl/apply`, data).then((r) => r.data),
  getVHostSSLStatus: (id: string) =>
    client.get<SslStatus>(`/api/vhosts/${id}/ssl/status`).then((r) => r.data),
  getVHostLogs: (id: string, tail?: number, date?: string) =>
    client.get<VHostLogs>(`/api/vhosts/${id}/logs`, { params: { tail, date } }).then((r) => r.data),

  getPlugins: () => client.get<Plugin[]>('/api/plugins').then((r) => r.data),
  runPlugin: (data: RunPluginRequest) =>
    client.post<unknown>('/api/plugins/run', data).then((r) => r.data),

  getConfig: () => client.get<Record<string, unknown>>('/api/config').then((r) => r.data),
  updateConfig: (data: Record<string, unknown>) =>
    client.put('/api/config', data).then((r) => r.data),

  getUsers: () => client.get<User[]>('/api/users').then((r) => r.data),

  changePassword: (old_password: string, new_password: string) =>
    client.put('/api/auth/password', { old_password, new_password }).then((r) => r.data),

  getFilesList: (vhost: string, path: string) =>
    client.get<FileEntry[]>('/api/admin/files/list', { params: { vhost, path } }).then((r) => r.data),
  readFile: (vhost: string, path: string) =>
    client.get<FileContent>('/api/admin/files/read', { params: { vhost, path } }).then((r) => r.data),
  writeFile: (vhost: string, path: string, content: string) =>
    client.post('/api/admin/files/write', { vhost, path, content }).then((r) => r.data),
  deleteFile: (vhost: string, path: string) =>
    client.delete('/api/admin/files/delete', { params: { vhost, path } }).then((r) => r.data),
  createDir: (vhost: string, path: string) =>
    client.post('/api/admin/files/mkdir', { vhost, path }).then((r) => r.data),
  renameFile: (vhost: string, old_path: string, new_path: string) =>
    client.post('/api/admin/files/rename', { vhost, old_path, new_path }).then((r) => r.data),
  uploadFile: (vhost: string, path: string, file: File) => {
    const fd = new FormData()
    fd.append('vhost', vhost)
    fd.append('path', path)
    fd.append('file', file)
    return client.post('/api/admin/files/upload', fd).then((r) => r.data)
  },
  compileScript: (vhost: string, path: string) =>
    client.post('/api/admin/scripts/compile', { vhost, path }).then((r) => r.data),
  testScript: (vhost: string, path: string, method: string, headers: Record<string, string>, body: unknown) =>
    client.post<{ status: number; headers: Record<string, string>; body: unknown }>('/api/admin/files/test-script', { vhost, path, method, headers, body }).then((r) => r.data),
  parseAnnotations: (vhost: string, path: string) =>
    client
      .get<{
        name: string
        description: string | null
        methods: string[]
        params: Array<{
          name: string
          param_type: string
          source: string
          required: boolean
          default: string | null
          description: string | null
          constraints: {
            validators: Array<{ type: string; value: unknown }>
            sanitizers: Array<{ type: string; value: unknown }>
          }
        }>
        version: string | null
      }>('/api/admin/files/annotations', { params: { vhost, path } })
      .then((r) => r.data),
  parseAnnotationsFromContent: (content: string) =>
    client
      .post<{
        name: string
        description: string | null
        methods: string[]
        params: Array<{
          name: string
          param_type: string
          source: string
          required: boolean
          default: string | null
          description: string | null
          constraints: {
            validators: Array<{ type: string; value: unknown }>
            sanitizers: Array<{ type: string; value: unknown }>
          }
        }>
        version: string | null
      }>('/api/admin/files/annotations/parse', { content })
      .then((r) => r.data),
}

export default client

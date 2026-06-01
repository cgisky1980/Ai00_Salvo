import React, { createContext, useContext, useState, useEffect, useCallback, useMemo } from 'react'
import { useNavigate } from 'react-router-dom'
import { api } from '../api/client'

interface JwtPayload {
  sub?: string
  username?: string
  role?: string
  exp?: number
}

function parseJwt(token: string): JwtPayload | null {
  try {
    const base64Url = token.split('.')[1]
    const base64 = base64Url.replace(/-/g, '+').replace(/_/g, '/')
    const jsonPayload = decodeURIComponent(
      atob(base64)
        .split('')
        .map((c) => '%' + ('00' + c.charCodeAt(0).toString(16)).slice(-2))
        .join('')
    )
    return JSON.parse(jsonPayload)
  } catch {
    return null
  }
}

interface AuthContextType {
  token: string | null
  user: { username: string; role: string } | null
  login: (username: string, password: string) => Promise<void>
  logout: () => void
  isAuthenticated: boolean
  isAdmin: boolean
  isOperator: boolean
}

const AuthContext = createContext<AuthContextType | undefined>(undefined)

export const AuthProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const navigate = useNavigate()
  const [token, setToken] = useState<string | null>(localStorage.getItem('access_token'))
  const [user, setUser] = useState<{ username: string; role: string } | null>(null)

  useEffect(() => {
    if (token) {
      const payload = parseJwt(token)
      if (payload && payload.exp && payload.exp * 1000 > Date.now()) {
        setUser({
          username: payload.username || payload.sub || '',
          role: payload.role || 'viewer',
        })
      } else {
        setToken(null)
        localStorage.removeItem('access_token')
        localStorage.removeItem('refresh_token')
        setUser(null)
      }
    } else {
      setUser(null)
    }
  }, [token])

  const login = useCallback(
    async (username: string, password: string) => {
      const res = await api.login({ username, password })
      localStorage.setItem('access_token', res.access_token)
      localStorage.setItem('refresh_token', res.refresh_token)
      setToken(res.access_token)
      const payload = parseJwt(res.access_token)
      setUser({
        username: payload?.username || username,
        role: payload?.role || 'viewer',
      })
      navigate('/dashboard')
    },
    [navigate]
  )

  const logout = useCallback(() => {
    api.logout().catch(() => {})
    localStorage.removeItem('access_token')
    localStorage.removeItem('refresh_token')
    setToken(null)
    setUser(null)
    navigate('/login')
  }, [navigate])

  const isAuthenticated = !!token && !!user
  const isAdmin = user?.role === 'admin'
  const isOperator = user?.role === 'admin' || user?.role === 'operator'

  const value = useMemo(
    () => ({
      token,
      user,
      login,
      logout,
      isAuthenticated,
      isAdmin,
      isOperator,
    }),
    [token, user, login, logout, isAuthenticated, isAdmin, isOperator]
  )

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}

export const useAuth = () => {
  const context = useContext(AuthContext)
  if (!context) throw new Error('useAuth must be used within AuthProvider')
  return context
}

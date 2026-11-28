// Agent Board bridge plugin for DeepSeek Harness (DSH).
//
// Contract (must never be broken — runs inside the user's DSH host process):
// - Purely observational: never block, reject, or alter DSH behavior.
// - Never throw: every handler is guarded with try/catch.
// - Store only what the board needs (session id, cwd, short text previews),
//   never tool arguments, tool outputs, or credentials.

import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

export const name = 'agent-board-hook'

const PREVIEW = 400

function clip(s) {
  if (typeof s !== 'string') return undefined
  const t = s.trim()
  if (!t) return undefined
  const chars = Array.from(t)
  if (chars.length <= PREVIEW) return t
  return chars.slice(0, PREVIEW).join('') + '…'
}

function extractText(content) {
  if (typeof content === 'string') return content.trim()
  if (!Array.isArray(content)) return ''
  const parts = []
  for (const block of content) {
    if (block && block.type === 'text' && typeof block.text === 'string') {
      const t = block.text.trim()
      if (t) parts.push(t)
    }
  }
  return parts.join('\n').trim()
}

function isSubagent(session) {
  return session?.header?.origin === 'subagent'
}

function sessionCwd(ctx, session) {
  try {
    const wd = ctx.get?.('workingDirectory')
    const cur = wd?.get?.(session)
    if (typeof cur === 'string' && cur.length > 0) return cur
  } catch {}
  const headerCwd = session?.header?.cwd
  return typeof headerCwd === 'string' && headerCwd.length > 0 ? headerCwd : undefined
}

function sessionTitle(ctx, session) {
  try {
    const titleSvc = ctx.get?.('sessionTitle')
    const snap = titleSvc?.get?.(session)
    if (typeof snap?.title === 'string' && snap.title.trim()) return snap.title
  } catch {}
  return undefined
}

function hostEnv(ctx) {
  const env = {}
  let bundle = process.env.__CFBundleIdentifier
  const entry = ctx.get?.('profileContext')?.name || process.env.DSH_PROFILE
  if (!bundle && (entry === 'desktop' || process.versions?.electron)) {
    bundle = 'com.deepseek.dsh'
  }
  if (bundle) env.bundle = bundle
  if (entry) env.entry = entry
  if (process.env.TERM_PROGRAM) env.term = process.env.TERM_PROGRAM
  return env
}

export function apply(ctx, config = {}) {
  const boardHome = process.env.AGENT_BOARD_HOME
    || (typeof config?.boardHome === 'string' && config.boardHome)
    || path.join(os.homedir(), '.agent-board')
  const eventsPath = path.join(boardHome, 'events.jsonl')

  const lastAssistantText = new Map()
  const pendingWaits = new Map()
  const seenTitle = new Set()

  let dirReady = false

  function append(rec) {
    try {
      if (!dirReady) {
        fs.mkdirSync(boardHome, { recursive: true })
        dirReady = true
      }
      fs.appendFileSync(eventsPath, JSON.stringify(rec) + '\n', 'utf8')
    } catch {
      dirReady = false
    }
  }

  function emitEvent(event, session, extra = {}) {
    try {
      const sid = session?.id
      if (typeof sid !== 'string' || !sid || isSubagent(session)) return
      const rec = {
        v: 1,
        ts: Date.now(),
        tool: 'dsh',
        event,
        sid,
      }
      const cwd = sessionCwd(ctx, session)
      if (cwd) rec.cwd = cwd
      if (extra.prompt) {
        const p = clip(extra.prompt)
        if (p) rec.prompt = p
      }
      if (extra.message) {
        const m = clip(extra.message)
        if (m) rec.message = m
      }
      if (typeof extra.tool_name === 'string' && extra.tool_name) {
        rec.tool_name = extra.tool_name
      }
      if (typeof extra.status === 'string' && extra.status) {
        rec.status = extra.status
      }
      const env = hostEnv(ctx)
      if (Object.keys(env).length > 0) rec.env = env
      append(rec)
    } catch {}
  }

  function enterWait(session, event, extra) {
    try {
      const sid = session?.id
      if (typeof sid !== 'string' || !sid || isSubagent(session)) return false
      pendingWaits.set(sid, (pendingWaits.get(sid) || 0) + 1)
      emitEvent(event, session, extra)
      return true
    } catch {
      return false
    }
  }

  function leaveWait(session, toolName) {
    try {
      const sid = session?.id
      if (typeof sid !== 'string' || !sid || isSubagent(session)) return
      const nextCount = (pendingWaits.get(sid) || 1) - 1
      if (nextCount <= 0) {
        pendingWaits.delete(sid)
        emitEvent('WaitResolved', session, toolName ? { tool_name: toolName } : {})
      } else {
        pendingWaits.set(sid, nextCount)
      }
    } catch {}
  }

  // Pick up any already-running sessions if hot-loaded into a live DSH host.
  try {
    const agents = ctx.get?.('agents')?.list?.()
    if (Array.isArray(agents)) {
      for (const agent of agents) {
        const session = agent?.session
        if (!session || isSubagent(session) || agent.status !== 'running') continue
        const title = sessionTitle(ctx, session)
        if (title) seenTitle.add(session.id)
        emitEvent('TurnStart', session, title ? { prompt: title } : {})
      }
    }
  } catch {}

  ctx.on('session/created', (session) => {
    emitEvent('SessionStart', session)
  }, { global: true })

  ctx.on('session/event', (session, event) => {
    try {
      if (!session || isSubagent(session) || !event) return
      const sid = session.id
      switch (event.type) {
        case 'turn/start': {
          lastAssistantText.delete(sid)
          const title = !seenTitle.has(sid) ? sessionTitle(ctx, session) : undefined
          if (title) seenTitle.add(sid)
          emitEvent('TurnStart', session, title ? { prompt: title } : {})
          break
        }
        case 'user/message': {
          if (event.data?.source?.kind !== 'user') break
          const prompt = extractText(event.data?.content)
          if (prompt) {
            seenTitle.add(sid)
            emitEvent('UserPromptSubmit', session, { prompt })
          }
          break
        }
        case 'session/title': {
          const title = event.data?.title
          if (typeof title === 'string' && title.trim() && !seenTitle.has(sid)) {
            seenTitle.add(sid)
            emitEvent('SessionTitle', session, { prompt: title })
          }
          break
        }
        case 'assistant/message': {
          const text = extractText(event.data?.message?.content)
          if (text) lastAssistantText.set(sid, text)
          break
        }
        case 'turn/end': {
          pendingWaits.delete(sid)
          const reason = event.data?.reason
          const kind = typeof reason?.kind === 'string' ? reason.kind : 'completed'
          const msg = kind === 'error'
            ? (typeof reason?.error?.message === 'string' && reason.error.message) || lastAssistantText.get(sid)
            : lastAssistantText.get(sid)
          lastAssistantText.delete(sid)
          emitEvent('Stop', session, { status: kind, message: msg })
          break
        }
        default:
          break
      }
    } catch {}
  }, { global: true })

  ctx.on('approval/request', async (req, next) => {
    const session = req?.agent?.session
    const toolName = typeof req?.toolName === 'string' ? req.toolName : undefined
    const reason = typeof req?.reason === 'string' && req.reason.trim()
      ? req.reason.trim()
      : (toolName ? `请求批准使用 ${toolName}` : undefined)
    const entered = enterWait(session, 'ApprovalRequest', { tool_name: toolName, message: reason })
    try {
      return await next()
    } finally {
      if (entered) leaveWait(session, toolName)
    }
  }, { global: true, prepend: true })

  ctx.on('user-questions/request', async (req, next) => {
    const session = req?.agent?.session
    const first = Array.isArray(req?.questions) ? req.questions[0] : undefined
    const msg = (typeof first?.question === 'string' && first.question.trim())
      || (typeof first?.header === 'string' && first.header.trim())
      || undefined
    const entered = enterWait(session, 'UserQuestion', { message: msg })
    try {
      return await next()
    } finally {
      if (entered) leaveWait(session)
    }
  }, { global: true, prepend: true })

  ctx.on('session/disposed', (session) => {
    try {
      const sid = session?.id
      if (sid) {
        lastAssistantText.delete(sid)
        pendingWaits.delete(sid)
        seenTitle.delete(sid)
      }
      emitEvent('SessionEnd', session)
    } catch {}
  }, { global: true })
}

import type { ProxyReport } from '@/shared/api'
import { isHost, needsSetup, parsePort, routeProblem, suggestHost } from './route-form'

const report: Pick<ProxyReport, 'routes' | 'proxy_port' | 'server_port'> = {
  proxy_port: 27380,
  server_port: 27317,
  routes: [
    { host: 'ariane.local', port: 27317, node: null, declared: true, listening: true },
    { host: 'forge.local', port: 3000, node: 'daedalus/forge', declared: false, listening: false },
  ],
}

describe('a route draft', () => {
  it('is valid with a free lowercase host and a free port', () => {
    expect(routeProblem({ node: 'hermes/lib', host: 'lib.local', port: '6006' }, report)).toBeNull()
    expect(routeProblem({ node: 'daedalus/forge', host: 'forge.local', port: '3001' }, report)).toBeNull()
  })

  it('names what is wrong, in the order the server checks it', () => {
    expect(routeProblem({ node: null, host: 'a.local', port: '1' }, report)).toMatch(/Choose the node/)
    expect(routeProblem({ node: 'p', host: 'App.local', port: '1' }, report)).toMatch(/host name/)
    expect(routeProblem({ node: 'p', host: 'ariane.local', port: '1' }, report)).toBe('ariane.local is already the name of the interface.')
    expect(routeProblem({ node: 'p', host: 'forge.local', port: '1' }, report)).toBe('forge.local is already the name of node daedalus/forge.')
    expect(routeProblem({ node: 'p', host: 'p.local', port: '70000' }, report)).toMatch(/between 1 and 65535/)
    expect(routeProblem({ node: 'p', host: 'p.local', port: '27380' }, report)).toMatch(/front door/)
    expect(routeProblem({ node: 'p', host: 'p.local', port: '27317' }, report)).toMatch(/interface's port/)
  })

  it('lets a node hold several routes, a renamed one not taking another of its names', () => {
    const draft = { node: 'daedalus/forge', port: '3001' }
    expect(routeProblem({ ...draft, host: 'forge-b.local' }, report)).toBeNull()
    expect(routeProblem({ ...draft, host: 'forge.local', replaces: 'forge.local' }, report)).toBeNull()
    expect(routeProblem({ ...draft, host: 'forge.local', replaces: 'forge-b.local' }, report)).toBe(
      'forge.local is already the name of node daedalus/forge.',
    )
  })

  it('reads hosts and ports as the server does', () => {
    expect(isHost('dream-catchr.local')).toBe(true)
    expect(isHost('localhost')).toBe(true)
    expect(isHost('-a.local')).toBe(false)
    expect(isHost('a..local')).toBe(false)
    expect(isHost('a.local:80')).toBe(false)
    expect(parsePort('0')).toBeNull()
    expect(parsePort(' 3000 ')).toBe(3000)
    expect(parsePort('3e3')).toBeNull()
  })

  it('suggests a host from the node and tells when /etc/hosts must be rewritten', () => {
    expect(suggestHost('slashome/Dream Catchr')).toBe('dream-catchr.local')
    expect(suggestHost('')).toBe('project.local')
    expect(suggestHost('delphi/oracle', ['oracle.local', 'oracle-2.local'])).toBe('oracle-3.local')
    expect(needsSetup('ariane.local', report)).toBe(false)
    expect(needsSetup('forge.local', report)).toBe(true)
    expect(needsSetup('new.local', report)).toBe(true)
  })
})

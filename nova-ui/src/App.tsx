import { useState, useEffect } from 'react'
import './App.css'
import { useNovaStream } from './hooks/useNovaStream'
import RiskCanvas from './components/RiskCanvas'

  const { state, connected } = useNovaStream();
  const [logs, setLogs] = useState<{time: string, msg: string, type: 'system'|'user'|'error'}[]>([
    { time: 'T-00:00:10', msg: 'NOVA ENGINE INITIALIZED', type: 'system' },
    { time: 'T-00:00:11', msg: 'SPATIAL HASH CONSTRUCTED [2,000 entities]', type: 'system' },
    { time: 'T-00:00:15', msg: 'REAL-WORLD TLE CATALOG LOADED', type: 'system' },
  ])
  const [input, setInput] = useState('')

  // Sync engine status to logs
  useEffect(() => {
    if (state?.status === 'AVOIDING') {
      const now = new Date();
      const timeStr = `T-${now.getMinutes().toString().padStart(2, '0')}:${now.getSeconds().toString().padStart(2, '0')}`;
      setLogs(prev => {
        if (prev.length > 0 && prev[prev.length - 1].msg === 'AUTO-AVOIDANCE SEQUENCE TRIGGERED') {
          return prev;
        }
        return [...prev, { time: timeStr, msg: 'AUTO-AVOIDANCE SEQUENCE TRIGGERED', type: 'error' }];
      });
    }
  }, [state?.status]);

  const handleCommand = async (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter' && input.trim()) {
      const now = new Date();
      const timeStr = `T-${now.getMinutes().toString().padStart(2, '0')}:${now.getSeconds().toString().padStart(2, '0')}`;
      const directive = input.trim();
      
      setLogs(prev => [...prev, { time: timeStr, msg: directive, type: 'user' }]);
      setInput('');

      try {
        const response = await fetch('http://localhost:8080/mission/directive', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ text: directive }),
        });

        if (response.ok) {
          const data = await response.json();
          setLogs(prev => [...prev, { time: timeStr, msg: data.message, type: 'system' }]);
        } else {
          throw new Error('Failed to reach Command Bridge');
        }
      } catch (err) {
        setLogs(prev => [...prev, { time: timeStr, msg: 'ERROR: ENGINE COMMAND BRIDGE OFFLINE', type: 'error' }]);
      }
    }
  }

  const riskLvl = state?.risk || 0;
  const status = state?.status || 'OFFLINE';
  const isConnected = connected && state;

  return (
    <div className={`app-container ${status === 'AVOIDING' ? 'emergency-glow' : ''}`}>
      {/* HEADER */}
      <header className="panel header-bar">
        <div className="logo">N.O.V.A.<span>_</span></div>
        <div className="status-indicator">
          <span className={isConnected ? '' : 'warning'}>
            SYS.STATE: {isConnected ? status : 'RECONNECTING...'}
          </span>
          <div className={`status-dot ${isConnected ? 'blink' : 'error'} ${status === 'AVOIDING' ? 'critical-pulse' : ''}`}></div>
        </div>
      </header>

      <div className="main-layout">
        {/* LEFT SIDEBAR - TELEMETRY */}
        <aside className="panel sidebar-left">
          <div className="panel-header">
            <h2 className="panel-title">Telemetry [AEGIS-PRO]</h2>
          </div>
          <div className="panel-content">
            <table className="data-table">
              <tbody>
                <tr>
                  <th>POS.X (km)</th>
                  <td className="data-value">{(state?.pos[0] || 0).toFixed(2)}</td>
                </tr>
                <tr>
                  <th>POS.Y (km)</th>
                  <td className="data-value">{(state?.pos[1] || 0).toFixed(2)}</td>
                </tr>
                <tr>
                  <th>POS.Z (km)</th>
                  <td className="data-value">{(state?.pos[2] || 0).toFixed(2)}</td>
                </tr>
                <tr>
                  <th>ALT (km)</th>
                  <td className={`data-value ${riskLvl > 0.6 ? 'warning' : ''}`}>
                    {(Math.sqrt((state?.pos[0]||0)**2 + (state?.pos[1]||0)**2 + (state?.pos[2]||0)**2) - 6371).toFixed(1)}
                  </td>
                </tr>
                <tr>
                  <th>ENGINE TICK</th>
                  <td className="data-value">{state?.tick || 0}</td>
                </tr>
                <tr>
                  <th>MAS BUS</th>
                  <td className="data-value green">ACTIVE</td>
                </tr>
              </tbody>
            </table>

            <div className="panel-header" style={{ marginTop: '24px' }}>
              <h2 className="panel-title">Active Manifolds</h2>
            </div>
            <div className="manifold-list">
              {state?.manifolds.map((m, i) => (
                <div key={i} className={`manifold-item ${state.selected_path === i ? 'selected' : ''}`}>
                  <span>PATH_{i.toString().padStart(2, '0')}</span>
                  <span className="manifold-cost">{(m.delta_v_cost).toFixed(2)} Δv</span>
                </div>
              ))}
            </div>
          </div>
        </aside>

        {/* MAIN VIEWPORT - TACTICAL OVERLAY */}
        <main className="panel main-view">
          <div className="viewport">
            <RiskCanvas 
              objects={state?.proximity_objects || []} 
              centerPos={state?.pos || [0,0,0]} 
              globalRisk={riskLvl}
            />
            <div className="grid-lines"></div>
            <div className="overlay-stats">
              <div>CATALOG: REAL-WORLD (ACTIVE + DEBRIS)</div>
              <div>R-FIELD DENSITY: {(riskLvl * 100).toFixed(2)}%</div>
            </div>
            
            {/* Satellite Node */}
            <div className={`sat-node ${status === 'AVOIDING' ? 'critical-pulse' : ''}`} style={{ left: '50%', top: '50%' }}>
              <div className="sat-label">AEGIS-PRO</div>
              <div className="sat-scanner"></div>
            </div>

            {/* Live Manifold Rendering */}
            {state?.manifolds.map((m, i) => (
              <div 
                key={i} 
                className={`manifold-path ${state.selected_path === i ? 'active-path' : 'ghost-path'}`}
                style={{ 
                  left: '50%', 
                  top: '50%', 
                  transform: `rotate(${(i - 6) * 10}deg)`,
                  width: `${150 + (m.safety_score * 50)}px`,
                  opacity: state.selected_path === i ? 1 : 0.2
                }}
              ></div>
            ))}
          </div>
        </main>

        {/* RIGHT SIDEBAR - RISK FIELD */}
        <aside className="panel sidebar-right">
          <div className="panel-header">
            <h2 className="panel-title">Risk Field Engine</h2>
          </div>
          <div className="panel-content">
            <table className="data-table">
              <tbody>
                <tr>
                  <th>TRACKED OBJECTS</th>
                  <td className="data-value">2,000</td>
                </tr>
                <tr>
                  <th>GRID CELL (km)</th>
                  <td className="data-value">100.0</td>
                </tr>
                <tr>
                  <th>RISK EVAL (µ)</th>
                  <td className={`data-value ${riskLvl > 0.8 ? 'warning' : ''}`}>{(riskLvl).toFixed(4)}</td>
                </tr>
                <tr>
                  <th>SMMD SOLVER</th>
                  <td className="data-value green">OPTIMAL</td>
                </tr>
              </tbody>
            </table>

            <div style={{ marginTop: '24px', marginBottom: '8px', fontSize: '11px', color: 'var(--color-gray-light)', letterSpacing: '1px' }}>
              PROBABILISTIC DANGER ZONE
            </div>
            <div className="risk-bar-container">
               <div className={`risk-bar-fill ${riskLvl > 0.8 ? 'danger' : ''}`} style={{ width: `${riskLvl * 100}%` }}></div>
               <div className="risk-bar-ghost" style={{ width: `${Math.random() * 100}%` }}></div>
            </div>
          </div>
        </aside>
      </div>

      {/* BOTTOM BAR - COMMAND PROMPT */}
      <footer className="panel bottom-bar">
        <div className="command-prompt">
          <div className="command-history">
            {logs.map((log, i) => (
              <div key={i} className="log-entry">
                <span className="log-time">[{log.time}]</span>
                <span className={`log-msg ${log.type}`}>{log.msg}</span>
              </div>
            ))}
          </div>
          <div className="command-input-area">
            <span className="prompt-char">&gt;</span>
            <input 
              type="text" 
              className="command-input" 
              placeholder="ENTER NLP DIRECTIVE (e.g. 'Optimize for fuel while maintaining 5km buffer')"
              value={input}
              onChange={e => setInput(e.target.value)}
              onKeyDown={handleCommand}
              autoFocus
            />
          </div>
        </div>
      </footer>
    </div>
  )
}

export default App

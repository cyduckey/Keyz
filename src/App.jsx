import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import './App.css';

const KIND_LABELS = {
  multi: 'Per-key',
  single: 'Sprite',
  simple: 'Category',
};

export default function App() {
  const [enabled, setEnabled] = useState(true);
  const [activePack, setActivePack] = useState('');
  const [soundpacks, setSoundpacks] = useState([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');

  useEffect(() => {
    let mounted = true;
    const unlisteners = [];

    async function init() {
      try {
        const [status, current, packs] = await Promise.all([
          invoke('get_status'),
          invoke('get_active_soundpack'),
          invoke('list_soundpacks'),
        ]);
        if (!mounted) return;
        setEnabled(status);
        setActivePack(current);
        setSoundpacks(packs);
        if (packs.length > 0) {
          setLoading(false);
        }
      } catch (err) {
        if (!mounted) return;
        setError(`Failed to initialize Keyz state: ${err}`);
        setLoading(false);
      }

      try {
        unlisteners.push(
          await listen('keyz://status-changed', (event) => {
            if (mounted) setEnabled(Boolean(event.payload));
          }),
          await listen('keyz://soundpack-changed', (event) => {
            if (mounted && typeof event.payload === 'string') {
              setActivePack(event.payload);
            }
          }),
          await listen('keyz://packs-loaded', (event) => {
            if (mounted && Array.isArray(event.payload)) {
              setSoundpacks(event.payload);
              setLoading(false);
            }
          }),
        );
      } catch (err) {
        if (mounted) {
          setError(`Failed to subscribe to backend events: ${err}`);
        }
      }
    }

    init();

    return () => {
      mounted = false;
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  const handleToggle = async () => {
    setError('');
    try {
      const status = await invoke('toggle_engine');
      setEnabled(status);
    } catch (err) {
      setError(`Failed to toggle engine: ${err}`);
    }
  };

  const handleSelectPack = async (packId) => {
    setError('');
    try {
      const selected = await invoke('change_soundpack', { packId });
      setActivePack(selected);
    } catch (err) {
      setError(`Failed to change soundpack: ${err}`);
    }
  };

  return (
    <div className="app">
      <header className="app-header">
        <div className="brand">
          <h1>Keyz</h1>
          <p className="subtitle">Mechanical keyboard sound engine</p>
        </div>

        <button
          type="button"
          className={`toggle-btn ${enabled ? 'is-active' : 'is-muted'}`}
          onClick={handleToggle}
          aria-pressed={enabled}
        >
          <span className="status-dot" aria-hidden="true" />
          {enabled ? 'Active' : 'Muted'}
        </button>
      </header>

      {error && (
        <div className="banner-error" role="alert">
          {error}
        </div>
      )}

      <main>
        <p className="section-label">
          Soundpacks {!loading && soundpacks.length > 0 ? `(${soundpacks.length})` : ''}
        </p>

        {loading && soundpacks.length === 0 ? (
          <div className="empty-state">Loading soundpacks…</div>
        ) : soundpacks.length === 0 ? (
          <div className="empty-state">
            No valid soundpacks were found. Add soundpack folders under{' '}
            <code>resources/soundpacks/</code> and restart Keyz.
          </div>
        ) : (
          <div className="pack-list" role="radiogroup" aria-label="Soundpack selection">
            {soundpacks.map((pack) => {
              const isSelected = activePack === pack.id;
              return (
                <button
                  key={pack.id}
                  type="button"
                  role="radio"
                  aria-checked={isSelected}
                  className={`pack-card ${isSelected ? 'is-selected' : ''}`}
                  onClick={() => handleSelectPack(pack.id)}
                >
                  <div className="pack-info">
                    <div className="pack-title-row">
                      <span className="pack-name">{pack.name}</span>
                      <span className="pack-badge">{KIND_LABELS[pack.kind] ?? pack.kind}</span>
                    </div>
                    <span className="pack-desc">{pack.description}</span>
                  </div>
                  <div className="pack-meta">
                    <span className="pack-count">{pack.sample_count} keys</span>
                    {isSelected && <span className="active-pill">Active</span>}
                  </div>
                </button>
              );
            })}
          </div>
        )}
      </main>
    </div>
  );
}

import React, { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';

export default function App() {
  const [enabled, setEnabled] = useState(true);
  const [activePack, setActivePack] = useState('kalih-box-white');

  const soundpacks = [
    { id: 'kalih-box-white', name: 'Kailh Box White', desc: 'Clicky • Metallic' },
    { id: 'cherry-mx-blue', name: 'Cherry MX Blue', desc: 'Tactile • Loud Click' },
    { id: 'Glorious panda', name: 'Glorious Panda', desc: 'Thocky • Tactile' },
    { id: 'Creams', name: 'NovelKeys Creams', desc: 'Smooth • Linear' },
    { id: 'Lincoln Typewriter', name: 'Lincoln Typewriter', desc: 'Vintage • Mechanical' },
    { id: 'Bruh', name: 'Bruh Sound', desc: 'Meme • Custom' },
    { id: 'eg-oreo', name: 'EG Oreo', desc: 'Sharp • Tactile' },
    { id: 'Fallout_Terminal', name: 'Fallout Terminal', desc: 'Retro • Sci-Fi' },
    { id: 'Gateron Reds - Revolt', name: 'Gateron Reds', desc: 'Soft • Linear' },
    { id: 'Razer Green (Blackwidow Elite) - A...', name: 'Razer Green', desc: 'Clicky • Tactile' },
  ];

  useEffect(() => {
    invoke('get_status').then(setEnabled).catch(console.error);
  }, []);

  const handleToggle = async () => {
    try {
      const status = await invoke('toggle_engine');
      setEnabled(status);
    } catch (err) {
      console.error('Failed to toggle engine:', err);
    }
  };

  const handleSelectPack = async (packId) => {
    try {
      await invoke('change_soundpack', { packId });
      setActivePack(packId);
    } catch (err) {
      console.error('Failed to change soundpack:', err);
    }
  };

  return (
    <div style={{
      padding: '24px',
      fontFamily: 'system-ui, -apple-system, sans-serif',
      background: '#0f172a',
      color: '#f8fafc',
      height: '100vh',
      boxSizing: 'border-box',
      overflowY: 'auto'
    }}>
      <header style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
        <h1 style={{ margin: 0, fontSize: '24px' }}>⚡ Keyz</h1>
        <button 
          onClick={handleToggle}
          style={{
            padding: '8px 18px',
            borderRadius: '9999px',
            border: 'none',
            background: enabled ? '#22c55e' : '#475569',
            color: '#fff',
            fontWeight: 'bold',
            cursor: 'pointer',
            transition: 'background 0.2s'
          }}
        >
          {enabled ? 'Active' : 'Muted'}
        </button>
      </header>

      <main style={{ marginTop: '28px' }}>
        <p style={{ color: '#94a3b8', marginBottom: '16px', fontSize: '14px' }}>Select Soundpack Profile:</p>
        <div style={{ display: 'grid', gap: '10px' }}>
          {soundpacks.map((pack) => {
            const isActive = activePack === pack.id;
            return (
              <div
                key={pack.id}
                onClick={() => handleSelectPack(pack.id)}
                style={{
                  padding: '14px 16px',
                  borderRadius: '10px',
                  background: isActive ? '#1e293b' : '#0f172a',
                  border: isActive ? '2px solid #3b82f6' : '1px solid #334155',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  cursor: 'pointer'
                }}
              >
                <div>
                  <div style={{ fontWeight: 'bold', fontSize: '15px' }}>{pack.name}</div>
                  <div style={{ fontSize: '12px', color: '#64748b', marginTop: '2px' }}>{pack.desc}</div>
                </div>
                {isActive && <span style={{ color: '#3b82f6', fontWeight: 'bold', fontSize: '14px' }}>✓ Active</span>}
              </div>
            );
          })}
        </div>
      </main>
    </div>
  );
}
import { useState, useEffect, useRef } from 'react';

export interface PathManifold {
  waypoints: [number, number, number][];
  safety_score: number;
  delta_v_cost: number;
}

export interface DebrisProxy {
  id: number;
  pos: [number, number, number];
  risk_impact: number;
}

export interface StreamState {
  tick: number;
  pos: [number, number, number];
  risk: number;
  status: string;
  manifolds: PathManifold[];
  selected_path: number;
  proximity_objects: DebrisProxy[];
}


export function useNovaStream(url: string = 'ws://localhost:8080/ws') {
  const [state, setState] = useState<StreamState | null>(null);
  const [connected, setConnected] = useState(false);
  const ws = useRef<WebSocket | null>(null);

  useEffect(() => {
    ws.current = new WebSocket(url);

    ws.current.onopen = () => {
      console.log('Connected to N.O.V.A. Engine');
      setConnected(true);
    };

    ws.current.onmessage = (event) => {
      const data = JSON.parse(event.data);
      setState(data);
    };

    ws.current.onclose = () => {
      console.log('Disconnected from N.O.V.A. Engine');
      setConnected(false);
    };

    return () => {
      ws.current?.close();
    };
  }, [url]);

  return { state, connected };
}

import React, { useRef, useEffect } from 'react';
import { DebrisProxy } from '../hooks/useNovaStream';

interface RiskCanvasProps {
  objects: DebrisProxy[];
  centerPos: [number, number, number];
  globalRisk: number;
}

const RiskCanvas: React.FC<RiskCanvasProps> = ({ objects, centerPos, globalRisk }) => {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let animationFrameId: number;

    const render = () => {
      const width = canvas.width;
      const height = canvas.height;
      
      // Clear with slight trail
      ctx.fillStyle = 'rgba(10, 10, 12, 0.15)';
      ctx.fillRect(0, 0, width, height);

      const centerX = width / 2;
      const centerY = height / 2;
      const scale = 0.5; // km to pixels

      // Draw Gaussian Risk Fog (Static pulse based on global risk)
      const gradient = ctx.createRadialGradient(centerX, centerY, 0, centerX, centerY, 100 + globalRisk * 300);
      gradient.addColorStop(0, `rgba(255, 62, 62, ${globalRisk * 0.2})`);
      gradient.addColorStop(1, 'rgba(255, 62, 62, 0)');
      ctx.fillStyle = gradient;
      ctx.fillRect(0, 0, width, height);

      // Draw Proximity Objects
      objects.forEach(obj => {
        // Relative position to satellite
        const dx = (obj.pos[0] - centerPos[0]) * scale;
        const dy = (obj.pos[1] - centerPos[1]) * scale;
        
        const x = centerX + dx;
        const y = centerY + dy;

        // Skip if off-screen
        if (x < -50 || x > width + 50 || y < -50 || y > height + 50) return;

        // Draw Debris Blob (Gaussian Blur approximation)
        const blobRadius = 15;
        const blobGradient = ctx.createRadialGradient(x, y, 0, x, y, blobRadius);
        blobGradient.addColorStop(0, 'rgba(255, 62, 62, 0.8)');
        blobGradient.addColorStop(0.4, 'rgba(255, 62, 62, 0.3)');
        blobGradient.addColorStop(1, 'rgba(255, 62, 62, 0)');
        
        ctx.fillStyle = blobGradient;
        ctx.beginPath();
        ctx.arc(x, y, blobRadius, 0, Math.PI * 2);
        ctx.fill();

        // Draw Velocity Vector (Mock for visual flair)
        ctx.strokeStyle = 'rgba(255, 255, 255, 0.2)';
        ctx.beginPath();
        ctx.moveTo(x, y);
        ctx.lineTo(x + 5, y + 5);
        ctx.stroke();
      });

      animationFrameId = requestAnimationFrame(render);
    };

    render();

    return () => {
      cancelAnimationFrame(animationFrameId);
    };
  }, [objects, centerPos, globalRisk]);

  return (
    <canvas 
      ref={canvasRef} 
      width={1200} 
      height={800} 
      style={{ 
        position: 'absolute', 
        top: 0, left: 0, 
        width: '100%', height: '100%',
        pointerEvents: 'none',
        mixBlendMode: 'screen'
      }} 
    />
  );
};

export default RiskCanvas;

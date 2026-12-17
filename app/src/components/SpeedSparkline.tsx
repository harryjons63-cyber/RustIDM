interface SpeedSparklineProps {
  samples: number[];
}

export function SpeedSparkline({ samples }: SpeedSparklineProps) {
  const width = 120;
  const height = 28;
  const data = samples.length >= 2 ? samples : [0, 0];
  const maxVal = Math.max(1, ...data);

  const points = data.map((val, idx) => {
    const x = (idx / (data.length - 1)) * width;
    const y = height - 3 - (val / maxVal) * (height - 6);
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  });

  const linePath = `M ${points.join(" L ")}`;
  const areaPath = `${linePath} L ${width},${height} L 0,${height} Z`;

  return (
    <svg
      viewBox={`0 0 ${width} ${height}`}
      className="w-28 h-7 overflow-visible shrink-0"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="speedGrad" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#10b981" stopOpacity="0.28" />
          <stop offset="100%" stopColor="#10b981" stopOpacity="0" />
        </linearGradient>
      </defs>
      <path d={areaPath} fill="url(#speedGrad)" />
      <path
        d={linePath}
        fill="none"
        stroke="#10b981"
        strokeWidth="1.75"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

import { useEffect, useState } from "react";
import { DEFAULT_LAYOUT, DEFAULT_OPACITY, getSettings, type Layout } from "./api/settings";
import { WidgetLayout } from "./widget/WidgetLayout";
import "./App.css";

function App() {
  const [view, setView] = useState<{ opacity: number; layout: Layout } | null>(null);

  useEffect(() => {
    getSettings()
      .then((s) => setView({ opacity: s.opacity, layout: s.layout }))
      .catch((e) => {
        console.error("설정을 불러오지 못했습니다", e);
        setView({ opacity: DEFAULT_OPACITY, layout: DEFAULT_LAYOUT });
      });
  }, []);

  if (view === null) return null;
  return <WidgetLayout opacity={view.opacity} layout={view.layout} />;
}

export default App;

import { useEffect, useState } from "react";
import { DEFAULT_OPACITY, getSettings } from "./api/settings";
import { WidgetLayout } from "./widget/WidgetLayout";
import "./App.css";

function App() {
  const [opacity, setOpacity] = useState<number | null>(null);

  useEffect(() => {
    getSettings()
      .then((s) => setOpacity(s.opacity))
      .catch((e) => {
        console.error("설정을 불러오지 못했습니다", e);
        setOpacity(DEFAULT_OPACITY);
      });
  }, []);

  if (opacity === null) return null;
  return <WidgetLayout opacity={opacity} />;
}

export default App;

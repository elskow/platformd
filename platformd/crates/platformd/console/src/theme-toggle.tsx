import { useEffect, useState } from "react";
import { Moon, Sun } from "@phosphor-icons/react";

import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { applyTheme, readTheme, type Theme } from "./theme";

export function useTheme() {
  const [theme, setTheme] = useState<Theme>(() => readTheme());

  useEffect(() => {
    applyTheme(theme, false);
  }, [theme]);

  useEffect(() => {
    const sync = () => setTheme(readTheme());
    window.addEventListener("storage", sync);
    window.addEventListener("focus", sync);
    return () => {
      window.removeEventListener("storage", sync);
      window.removeEventListener("focus", sync);
    };
  }, []);

  const toggle = () => {
    const next: Theme = theme === "dark" ? "light" : "dark";
    applyTheme(next);
    setTheme(next);
  };

  return { theme, light: theme === "light", toggle };
}

export function ThemeToggle({
  light,
  onToggle,
  className = "",
}: {
  light: boolean;
  onToggle: () => void;
  className?: string;
}) {
  const label = light ? "Switch to dark mode" : "Switch to light mode";
  return (
    <Tooltip content={label} side="bottom">
      <Button
        type="button"
        variant="ghost"
        size="icon"
        className={`text-muted hover:text-fg ${className}`}
        aria-label={label}
        aria-pressed={!light}
        onClick={onToggle}
      >
        {light ? <Moon className="size-4" aria-hidden="true" /> : <Sun className="size-4" aria-hidden="true" />}
      </Button>
    </Tooltip>
  );
}

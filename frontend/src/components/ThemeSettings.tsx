/**
 * ThemeSettings Component
 * 
 * Full settings panel for theme customization
 * Allows users to:
 * - Choose between light, dark, and system theme
 * - See live preview of theme changes
 * - Manage theme persistence
 * 
 * Suitable for use in settings pages or preference panels
 */

'use client';

import React from 'react';
import { useThemeContext } from '@/components/providers/ThemeProvider';
import { type ThemeMode } from '@/services/themeManager';

export interface ThemeSettingsProps {
  /**
   * Optional title to display
   */
  title?: string;
  /**
   * Optional CSS class for custom styling
   */
  className?: string;
}

/**
 * ThemeOption Component - Radio button option for theme selection
 */
function ThemeOption({
  value,
  label,
  description,
  selected,
  onChange,
  icon,
}: {
  value: ThemeMode;
  label: string;
  description: string;
  selected: boolean;
  onChange: (value: ThemeMode) => void;
  icon: React.ReactNode;
}) {
  return (
    <button
      onClick={() => onChange(value)}
      className={`w-full text-left p-4 rounded-lg border-2 transition-all duration-200 ${
        selected
          ? 'border-primary bg-primary/5'
          : 'border-border hover:border-primary/50 bg-background'
      }`}
      type="button"
      role="radio"
      aria-checked={selected}
    >
      <div className="flex items-start gap-3">
        <div className="flex-shrink-0 mt-1">{icon}</div>
        <div className="flex-1">
          <div className={`font-semibold text-sm ${selected ? 'text-primary' : 'text-foreground'}`}>
            {label}
          </div>
          <div className="text-xs text-muted-foreground mt-1">{description}</div>
        </div>
        <div
          className={`flex-shrink-0 w-4 h-4 rounded-full border-2 mt-1 ${
            selected ? 'border-primary bg-primary' : 'border-border'
          }`}
          aria-hidden="true"
        />
      </div>
    </button>
  );
}

/**
 * ThemePreview Component - Visual preview of theme colors
 */
function ThemePreview({ isDark }: { isDark: boolean }) {
  return (
    <div className={`rounded-lg p-6 border ${isDark ? 'bg-background border-border' : 'bg-background border-border'}`}>
      <div className="text-xs font-semibold text-muted-foreground mb-4">Theme Preview</div>
      
      <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
        {/* Primary */}
        <div className="space-y-2">
          <div className="w-full h-10 rounded bg-primary"></div>
          <div className="text-xs text-muted-foreground">Primary</div>
        </div>
        
        {/* Success */}
        <div className="space-y-2">
          <div className="w-full h-10 rounded bg-success"></div>
          <div className="text-xs text-muted-foreground">Success</div>
        </div>
        
        {/* Warning */}
        <div className="space-y-2">
          <div className="w-full h-10 rounded bg-warning"></div>
          <div className="text-xs text-muted-foreground">Warning</div>
        </div>
        
        {/* Destructive */}
        <div className="space-y-2">
          <div className="w-full h-10 rounded bg-destructive"></div>
          <div className="text-xs text-muted-foreground">Destructive</div>
        </div>
        
        {/* Card */}
        <div className="space-y-2">
          <div className="w-full h-10 rounded border border-border bg-card"></div>
          <div className="text-xs text-muted-foreground">Card</div>
        </div>
        
        {/* Muted */}
        <div className="space-y-2">
          <div className="w-full h-10 rounded bg-muted"></div>
          <div className="text-xs text-muted-foreground">Muted</div>
        </div>
        
        {/* Info */}
        <div className="space-y-2">
          <div className="w-full h-10 rounded bg-info"></div>
          <div className="text-xs text-muted-foreground">Info</div>
        </div>
        
        {/* Border */}
        <div className="space-y-2">
          <div className="w-full h-10 rounded border-2 border-border"></div>
          <div className="text-xs text-muted-foreground">Border</div>
        </div>
      </div>
    </div>
  );
}

/**
 * InfoIcon Component
 */
function InfoIcon() {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 24 24"
      fill="currentColor"
      className="w-5 h-5 text-primary"
    >
      <circle cx="12" cy="12" r="10" />
      <text x="12" y="16" textAnchor="middle" fill="white" fontSize="14" fontWeight="bold">
        i
      </text>
    </svg>
  );
}

/**
 * SunIcon Component
 */
function SunIcon() {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 24 24"
      fill="currentColor"
      className="w-5 h-5 text-amber-500"
    >
      <circle cx="12" cy="12" r="5" fill="currentColor" />
      <line x1="12" y1="1" x2="12" y2="3" stroke="currentColor" strokeWidth="2" />
      <line x1="12" y1="21" x2="12" y2="23" stroke="currentColor" strokeWidth="2" />
      <line x1="4.22" y1="4.22" x2="5.64" y2="5.64" stroke="currentColor" strokeWidth="2" />
      <line x1="18.36" y1="18.36" x2="19.78" y2="19.78" stroke="currentColor" strokeWidth="2" />
      <line x1="1" y1="12" x2="3" y2="12" stroke="currentColor" strokeWidth="2" />
      <line x1="21" y1="12" x2="23" y2="12" stroke="currentColor" strokeWidth="2" />
      <line x1="4.22" y1="19.78" x2="5.64" y2="18.36" stroke="currentColor" strokeWidth="2" />
      <line x1="18.36" y1="5.64" x2="19.78" y2="4.22" stroke="currentColor" strokeWidth="2" />
    </svg>
  );
}

/**
 * MoonIcon Component
 */
function MoonIcon() {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 24 24"
      fill="currentColor"
      className="w-5 h-5 text-blue-600"
    >
      <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" />
    </svg>
  );
}

/**
 * MonitorIcon Component
 */
function MonitorIcon() {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 24 24"
      fill="currentColor"
      className="w-5 h-5 text-primary"
    >
      <rect x="2" y="3" width="20" height="14" rx="2" fill="none" stroke="currentColor" strokeWidth="2" />
      <line x1="8" y1="21" x2="16" y2="21" stroke="currentColor" strokeWidth="2" />
      <line x1="12" y1="17" x2="12" y2="21" stroke="currentColor" strokeWidth="2" />
    </svg>
  );
}

/**
 * ThemeSettings Component
 */
export function ThemeSettings({
  title = 'Theme Settings',
  className = '',
}: ThemeSettingsProps) {
  const { mode, isDark, setMode, isLoading } = useThemeContext();

  const handleModeChange = (newMode: ThemeMode) => {
    setMode(newMode);
  };

  return (
    <div className={`space-y-6 ${className}`}>
      {/* Header */}
      {title && (
        <div>
          <h2 className="text-lg font-semibold text-foreground">{title}</h2>
          <p className="text-sm text-muted-foreground mt-1">
            Customize how PrediFi looks on your device
          </p>
        </div>
      )}

      {/* Theme Options */}
      <div className="space-y-3">
        <div className="text-xs font-semibold text-muted-foreground uppercase tracking-wider">
          Theme Mode
        </div>
        
        <div className="grid gap-3">
          <ThemeOption
            value="light"
            label="Light"
            description="Always use light theme"
            selected={mode === 'light'}
            onChange={handleModeChange}
            icon={<SunIcon />}
          />
          
          <ThemeOption
            value="dark"
            label="Dark"
            description="Always use dark theme"
            selected={mode === 'dark'}
            onChange={handleModeChange}
            icon={<MoonIcon />}
          />
          
          <ThemeOption
            value="system"
            label="System"
            description="Follow system preference"
            selected={mode === 'system'}
            onChange={handleModeChange}
            icon={<MonitorIcon />}
          />
        </div>
      </div>

      {/* Current Theme Status */}
      <div className="p-4 rounded-lg bg-muted/50 border border-border">
        <div className="text-sm text-foreground">
          <span className="font-semibold">Current theme:</span>{' '}
          <span className="text-primary font-medium capitalize">{isDark ? 'Dark' : 'Light'}</span>
        </div>
        {mode === 'system' && (
          <div className="text-xs text-muted-foreground mt-2">
            Following system preference
          </div>
        )}
      </div>

      {/* Theme Preview */}
      <ThemePreview isDark={isDark} />

      {/* Info */}
      <div className="p-3 rounded-lg bg-info/10 border border-info/30 flex gap-3">
        <InfoIcon />
        <div className="text-xs text-foreground">
          Your theme preference is saved and will persist across sessions.
        </div>
      </div>
    </div>
  );
}

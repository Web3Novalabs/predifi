/**
 * ThemeToggle Component
 * 
 * Reusable button component for toggling between light and dark themes
 * Can be placed in header, navbar, settings, or anywhere in the app
 * 
 * Features:
 * - Clean UI with icons for light/dark modes
 * - Smooth transitions
 * - Accessible with proper ARIA labels
 * - Works with theme persistence
 * - Customizable styling
 */

'use client';

import React, { useMemo } from 'react';
import { useThemeContext } from '@/components/providers/ThemeProvider';

export interface ThemeToggleProps {
  /**
   * Optional CSS class for custom styling
   */
  className?: string;
  /**
   * Variant of the button (default, outline, etc.)
   */
  variant?: 'default' | 'outline' | 'ghost';
  /**
   * Size of the button
   */
  size?: 'sm' | 'md' | 'lg';
  /**
   * Show text label alongside icon
   */
  showLabel?: boolean;
  /**
   * Custom label text
   */
  label?: string;
}

/**
 * Sun Icon - Light theme indicator
 */
function SunIcon() {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      className="w-5 h-5"
      aria-hidden="true"
    >
      <circle cx="12" cy="12" r="5" />
      <line x1="12" y1="1" x2="12" y2="3" />
      <line x1="12" y1="21" x2="12" y2="23" />
      <line x1="4.22" y1="4.22" x2="5.64" y2="5.64" />
      <line x1="18.36" y1="18.36" x2="19.78" y2="19.78" />
      <line x1="1" y1="12" x2="3" y2="12" />
      <line x1="21" y1="12" x2="23" y2="12" />
      <line x1="4.22" y1="19.78" x2="5.64" y2="18.36" />
      <line x1="18.36" y1="5.64" x2="19.78" y2="4.22" />
    </svg>
  );
}

/**
 * Moon Icon - Dark theme indicator
 */
function MoonIcon() {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      className="w-5 h-5"
      aria-hidden="true"
    >
      <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" />
    </svg>
  );
}

/**
 * ThemeToggle Component
 */
export function ThemeToggle({
  className = '',
  variant = 'default',
  size = 'md',
  showLabel = false,
  label,
}: ThemeToggleProps) {
  const { isDark, toggleTheme, isLoading } = useThemeContext();

  const buttonClasses = useMemo(() => {
    const baseClasses = 'inline-flex items-center justify-center gap-2 font-medium transition-colors duration-200 disabled:opacity-50 disabled:cursor-not-allowed';
    
    const sizeClasses = {
      sm: 'px-2 py-1 text-xs',
      md: 'px-3 py-2 text-sm',
      lg: 'px-4 py-3 text-base',
    };
    
    const variantClasses = {
      default: 'bg-primary text-primary-foreground hover:bg-primary/90 active:bg-primary/80',
      outline: 'border border-input bg-background text-foreground hover:bg-muted active:bg-muted/80',
      ghost: 'text-foreground hover:bg-muted active:bg-muted/80',
    };
    
    return `${baseClasses} ${sizeClasses[size]} ${variantClasses[variant]} ${className}`.trim();
  }, [variant, size, className]);

  const displayLabel = label || (isDark ? 'Light mode' : 'Dark mode');

  return (
    <button
      onClick={toggleTheme}
      disabled={isLoading}
      className={buttonClasses}
      aria-label={displayLabel}
      title={displayLabel}
      type="button"
    >
      {isDark ? <SunIcon /> : <MoonIcon />}
      {showLabel && <span>{isDark ? 'Light' : 'Dark'}</span>}
    </button>
  );
}

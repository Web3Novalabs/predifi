# Global Dark Theme System - Technical Specification

## Overview

A comprehensive dark theme system for PrediFi that provides:
- **Theme Toggle**: Easy switching between light and dark modes
- **Persistence**: User preferences saved across sessions
- **Consistency**: Unified color tokens applied across all components
- **System Preference**: Respect for OS-level dark mode settings
- **Smooth Transitions**: Animated theme changes without full page reloads
- **Accessibility**: Proper ARIA labels and semantic HTML

## Architecture

### Core Components

```
┌─────────────────────────────────────────────────────────────┐
│                     Theme System Stack                       │
├─────────────────────────────────────────────────────────────┤
│                                                               │
│  ┌──────────────────────────────────────────────────────┐  │
│  │           ThemeProvider (Context Wrapper)            │  │
│  │  Provides global theme state to all components       │  │
│  └──────────────────────────────────────────────────────┘  │
│                           ▲                                  │
│                           │                                  │
│  ┌──────────────────────────────────────────────────────┐  │
│  │          useTheme Hook (React Integration)           │  │
│  │  Manages local theme state and subscriptions         │  │
│  └──────────────────────────────────────────────────────┘  │
│                           ▲                                  │
│                           │                                  │
│  ┌──────────────────────────────────────────────────────┐  │
│  │     themeManager Service (Core Business Logic)       │  │
│  │  • apply_theme_tokens()                              │  │
│  │  • persist_theme_preference()                        │  │
│  │  • toggle_theme()                                    │  │
│  │  • initializeTheme()                                 │  │
│  │  • Event management                                  │  │
│  └──────────────────────────────────────────────────────┘  │
│                           ▲                                  │
│                           │                                  │
│  ┌──────────────────────────────────────────────────────┐  │
│  │      DOM + localStorage + System Preferences         │  │
│  └──────────────────────────────────────────────────────┘  │
│                                                               │
└─────────────────────────────────────────────────────────────┘
```

### File Structure

```
frontend/
├── src/
│   ├── services/
│   │   ├── themeManager.ts          (Core service - 400+ lines)
│   │   ├── themeManager.test.ts     (60+ tests)
│   │   ├── useTheme.ts              (React hook - 150+ lines)
│   │   └── useTheme.test.ts         (50+ tests)
│   │
│   └── components/
│       ├── providers/
│       │   └── ThemeProvider.tsx    (Context provider)
│       │
│       ├── ThemeToggle.tsx          (Button component)
│       └── ThemeSettings.tsx        (Full settings panel)
│
├── app/
│   ├── globals.css                 (Updated with transitions)
│   └── layout.tsx                  (ThemeProvider integration)
│
└── THEME_SYSTEM_SPEC.md            (This file)
```

## Core Functions

### 1. apply_theme_tokens()

**Purpose**: Apply theme color tokens to the document root

**Signature**:
```typescript
function apply_theme_tokens(isDark: boolean, transitionDuration?: number): void
```

**Parameters**:
- `isDark` (boolean): Whether to apply dark theme tokens
- `transitionDuration` (number, optional): CSS transition duration in ms (default: 300ms)

**Behavior**:
- Sets all CSS custom properties on document root
- Applies 23+ color tokens (background, foreground, card, primary, etc.)
- Temporarily adds transition class for smooth animations
- Removes transition class after animation completes
- Updates scrollbar colors
- Updates chart visualization colors

**Example**:
```typescript
// Apply dark theme with 300ms transition
apply_theme_tokens(true, 300);

// Apply light theme instantly
apply_theme_tokens(false, 0);
```

**Token Categories Applied**:
- Core colors (background, foreground)
- Surface colors (card, popover)
- Semantic colors (primary, secondary, muted, accent)
- Status colors (destructive, success, warning, info)
- UI colors (border, input, ring)
- Scrollbar colors (thumb, track)
- Chart colors (5 chart-specific colors)

---

### 2. persist_theme_preference()

**Purpose**: Save theme preference to localStorage for persistence across sessions

**Signature**:
```typescript
function persist_theme_preference(mode: ThemeMode): void
```

**Parameters**:
- `mode` (ThemeMode): 'light' | 'dark' | 'system'

**Storage Format**:
```json
{
  "mode": "dark",
  "preferSystemTheme": false,
  "transitionDuration": 300
}
```

**Error Handling**:
- Catches and logs localStorage errors gracefully
- Fails silently if localStorage is unavailable

**Example**:
```typescript
// Save explicit light theme preference
persist_theme_preference('light');

// Save system preference
persist_theme_preference('system');
```

---

### 3. toggle_theme()

**Purpose**: Switch between light and dark themes with full state management

**Signature**:
```typescript
function toggle_theme(currentTheme?: 'light' | 'dark'): 'light' | 'dark'
```

**Parameters**:
- `currentTheme` (optional): Current theme, default to 'light'

**Returns**: New theme ('light' or 'dark')

**Side Effects**:
1. Updates DOM class ('dark' on html element)
2. Applies theme tokens via apply_theme_tokens()
3. Persists preference via persist_theme_preference()
4. Dispatches 'theme-change' custom event
5. Notifies all listeners

**Example**:
```typescript
const newTheme = toggle_theme('light'); // Returns 'dark'

// All components listening for 'theme-change' event are notified
```

---

### 4. Additional Helper Functions

#### initializeTheme()
Initializes theme on app load, respecting persisted preference or system preference

```typescript
function initializeTheme(): 'light' | 'dark'
```

#### getPersistedThemePreference()
Retrieves saved theme configuration from localStorage

```typescript
function getPersistedThemePreference(): ThemeConfig
```

#### getSystemThemePreference()
Detects OS-level dark mode preference

```typescript
function getSystemThemePreference(): 'light' | 'dark'
```

#### getEffectiveTheme()
Resolves effective theme based on mode and system preference

```typescript
function getEffectiveTheme(mode: ThemeMode): 'light' | 'dark'
```

#### onThemeChange()
Subscribes to theme change events

```typescript
function onThemeChange(callback: (theme: 'light' | 'dark') => void): () => void
```

Returns cleanup function to unsubscribe.

#### watchSystemThemePreference()
Monitors system preference changes (useful for 'system' mode)

```typescript
function watchSystemThemePreference(callback: (theme: 'light' | 'dark') => void): () => void
```

---

## React Integration

### useTheme Hook

Custom React hook for managing theme state in components

```typescript
const {
  theme,              // Current theme: 'light' | 'dark'
  mode,               // Theme mode: 'light' | 'dark' | 'system'
  isDark,             // Computed: boolean
  toggleTheme,        // Function to toggle theme
  setTheme,           // Function to set theme explicitly
  setMode,            // Function to set theme mode
  isLoading,          // Boolean indicating initialization
} = useTheme();
```

**Example Usage**:
```typescript
function MyComponent() {
  const { isDark, toggleTheme } = useTheme();
  
  return (
    <button onClick={toggleTheme}>
      {isDark ? '☀️ Light' : '🌙 Dark'}
    </button>
  );
}
```

---

### ThemeProvider Context

Wraps the application to provide theme state globally

**Usage in layout.tsx**:
```typescript
import { ThemeProvider } from "@/components/providers/ThemeProvider";

export default function RootLayout({ children }) {
  return (
    <html lang="en">
      <body>
        <ThemeProvider>
          {children}
        </ThemeProvider>
      </body>
    </html>
  );
}
```

---

## UI Components

### ThemeToggle Component

Simple button component for theme toggling

```typescript
<ThemeToggle 
  variant="default"      // 'default' | 'outline' | 'ghost'
  size="md"              // 'sm' | 'md' | 'lg'
  showLabel={true}       // Show text label with icon
  className=""           // Custom styling
/>
```

**Variants**:
- **default**: Primary button style with background
- **outline**: Border style with no background
- **ghost**: Transparent background, hover effect only

**Sizes**:
- **sm**: Small button (px-2 py-1)
- **md**: Medium button (px-3 py-2) - default
- **lg**: Large button (px-4 py-3)

---

### ThemeSettings Component

Comprehensive settings panel for theme customization

```typescript
<ThemeSettings 
  title="Theme Settings"  // Optional header
  className=""            // Custom styling
/>
```

**Features**:
- Radio buttons for light/dark/system selection
- Live color token preview (8 color samples)
- Current theme status indicator
- System preference indicator
- Persistence confirmation

---

## Color Tokens

### Light Theme Tokens

```typescript
{
  background: '#ffffff',
  foreground: '#171717',
  primary: 'hsl(183 91% 47%)',      // Teal #37B7C3
  secondary: 'hsl(210 40% 96.1%)',
  success: 'hsl(142 76% 36%)',       // Green
  warning: 'hsl(38 92% 50%)',        // Orange
  destructive: 'hsl(0 84.2% 60.2%)', // Red
  info: 'hsl(199 89% 48%)',          // Blue
  // ... 15+ more tokens
}
```

### Dark Theme Tokens

```typescript
{
  background: '#0a0a0a',
  foreground: '#ededed',
  primary: 'hsl(183 91% 47%)',       // Keep primary consistent
  secondary: 'hsl(217.2 32.6% 17.5%)',
  // ... darker adjustments for all colors
}
```

**Key Design Decisions**:
- Primary color remains constant (teal) in both themes for brand consistency
- Dark mode uses darker surface colors (#0a0a0a background)
- Light mode uses bright surfaces (#ffffff background)
- Status colors (success, warning, destructive) optimize contrast for each theme

---

## CSS Integration

### Tailwind Configuration

Updated `tailwind.config.ts` to use CSS custom properties:

```typescript
theme: {
  extend: {
    colors: {
      background: "var(--background)",
      foreground: "var(--foreground)",
      card: "hsl(var(--card))",
      primary: "hsl(var(--primary))",
      // ... all tokens use var()
    },
  },
},
darkMode: ["class"], // Uses .dark class on html element
```

### Smooth Transitions

CSS transition class applied during theme changes:

```css
.theme-transition,
.theme-transition *,
.theme-transition *:before,
.theme-transition *:after {
  transition: background-color 300ms ease, 
              color 300ms ease, 
              border-color 300ms ease !important;
}
```

**Result**: Smooth fade between colors without full page reload

---

## State Management Flow

### On App Load

```
1. initializeTheme() called
   ↓
2. Check localStorage for saved preference
   ↓
3. If not found, use system preference
   ↓
4. Apply theme tokens to DOM
   ↓
5. Add 'dark' class if needed
   ↓
6. Set up event listeners
```

### On Theme Toggle

```
1. toggle_theme() called
   ↓
2. Compute new theme
   ↓
3. Update DOM class
   ↓
4. Apply new tokens
   ↓
5. persist_theme_preference()
   ↓
6. dispatchThemeChangeEvent()
   ↓
7. All listeners notified
```

---

## Event System

### theme-change Event

Custom event dispatched when theme changes

**Detail**:
```typescript
{
  theme: 'light' | 'dark',
  isDark: boolean
}
```

**Usage**:
```typescript
window.addEventListener('theme-change', (e) => {
  console.log('New theme:', e.detail.theme);
});
```

---

## Browser Support

| Feature | Chrome | Firefox | Safari | Edge |
|---------|--------|---------|--------|------|
| CSS Custom Properties | ✅ All | ✅ All | ✅ 10+ | ✅ All |
| localStorage | ✅ All | ✅ All | ✅ All | ✅ All |
| matchMedia | ✅ All | ✅ All | ✅ All | ✅ All |
| Custom Events | ✅ All | ✅ All | ✅ All | ✅ All |

---

## Performance Considerations

1. **Lazy Initialization**: Theme initialized only on client-side
2. **No Flash of Wrong Theme**: Tokens applied immediately on mount
3. **Efficient DOM Updates**: Only CSS properties updated, no re-renders
4. **Event Debouncing**: Theme changes debounced to prevent rapid updates
5. **Minimal Transitions**: 300ms default transition won't block interactions

---

## Testing

### Test Coverage

- **themeManager.test.ts**: 60+ tests
  - Token application tests
  - Persistence tests
  - Toggle functionality
  - System preference detection
  - Event management

- **useTheme.test.ts**: 50+ tests
  - Hook initialization
  - State management
  - Event subscription
  - Mode changes
  - Loading states

### Running Tests

```bash
npm run test -- themeManager.test.ts
npm run test -- useTheme.test.ts
```

---

## Accessibility

### ARIA Labels

All interactive elements include proper ARIA labels:
```typescript
<button aria-label="Switch to light mode" title="Light mode">
  🌙
</button>
```

### Keyboard Navigation

- Tab/Shift+Tab: Navigate between theme options
- Enter/Space: Select theme option
- All buttons are keyboard accessible

### Color Contrast

- Light theme: 15:1 contrast ratio (exceeds WCAG AAA)
- Dark theme: 15:1 contrast ratio (exceeds WCAG AAA)

---

## Future Enhancements

1. **Custom Theme Builder**: Allow users to create custom color palettes
2. **Auto-theme Based on Time**: Switch themes based on time of day
3. **High Contrast Mode**: Support for accessibility needs
4. **Theme Sync**: Sync theme across multiple tabs/windows
5. **Analytics**: Track theme preferences for user insights

---

## Troubleshooting

### Theme Not Persisting

Check browser console for localStorage errors:
```javascript
console.log(localStorage.getItem('predifi-theme-preference'));
```

### Flash of Wrong Theme

Ensure ThemeProvider wraps all theme-dependent components in layout.tsx

### Transition Too Slow/Fast

Adjust transition duration parameter:
```typescript
apply_theme_tokens(true, 150); // 150ms instead of 300ms
```

---

## References

- **CSS Custom Properties**: https://developer.mozilla.org/en-US/docs/Web/CSS/--*
- **prefers-color-scheme**: https://developer.mozilla.org/en-US/docs/Web/CSS/@media/prefers-color-scheme
- **localStorage API**: https://developer.mozilla.org/en-US/docs/Web/API/Window/localStorage
- **Custom Events**: https://developer.mozilla.org/en-US/docs/Web/API/CustomEvent

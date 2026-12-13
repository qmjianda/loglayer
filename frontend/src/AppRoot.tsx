import React from 'react';
import App from './App';
import { ErrorBoundary } from './components/ErrorBoundary';

/** 应用根节点：StrictMode + 根级错误边界，避免单个组件异常导致整页空白。 */
export function AppRoot() {
  return (
    <React.StrictMode>
      <ErrorBoundary>
        <App />
      </ErrorBoundary>
    </React.StrictMode>
  );
}

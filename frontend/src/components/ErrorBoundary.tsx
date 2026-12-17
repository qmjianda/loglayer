import { logger } from '../utils/logger';
import React, { Component, ErrorInfo, ReactNode } from 'react';

interface Props {
  children: ReactNode;
  fallback?: ReactNode;
  onError?: (error: Error, errorInfo: ErrorInfo) => void;
}

interface State {
  hasError: boolean;
  error: Error | null;
}

export class ErrorBoundary extends Component<Props, State> {
  constructor(props: Props) {
    super(props);
    this.state = {
      hasError: false,
      error: null,
    };
  }

  static getDerivedStateFromError(error: Error): State {
    return {
      hasError: true,
      error,
    };
  }

  componentDidCatch(error: Error, errorInfo: ErrorInfo): void {
    logger.error('ErrorBoundary', 'Caught error:', error, errorInfo);
    this.props.onError?.(error, errorInfo);
  }

  render(): ReactNode {
    if (this.state.hasError) {
      if (this.props.fallback) {
        return this.props.fallback;
      }

      return (
        <div className="flex flex-col items-center justify-center h-full bg-theme-base text-theme-primary p-8">
          <div className="max-w-lg w-full bg-theme-surface rounded-lg border border-theme-danger/40 p-6">
            <div className="flex items-center gap-3 mb-4">
              <div className="w-10 h-10 rounded-full bg-theme-danger/20 flex items-center justify-center">
                <svg
                  className="w-5 h-5 text-theme-danger"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth={2}
                    d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z"
                  />
                </svg>
              </div>
              <div>
                <h2 className="text-lg font-semibold text-theme-danger">渲染错误</h2>
                <p className="text-xs text-theme-muted">页面组件渲染出错</p>
              </div>
            </div>

            <div className="bg-theme-base rounded p-3 mb-4 max-h-32 overflow-auto">
              <pre className="text-xs text-theme-danger font-mono whitespace-pre-wrap">
                {this.state.error?.message || '未知错误'}
              </pre>
            </div>

            <button
              type="button"
              onClick={() => this.setState({ hasError: false, error: null })}
              className="w-full py-2 px-4 bg-theme-accent-strong hover:brightness-90 text-white rounded text-sm font-medium transition-colors cursor-pointer"
            >
              重试
            </button>
          </div>
        </div>
      );
    }

    return this.props.children;
  }
}

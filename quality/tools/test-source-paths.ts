export const isJsTestFile = (file: string): boolean =>
  /(?:^|[/.])(?:test|spec)\.[cm]?[jt]sx?$/.test(file);

export const isRustTestFile = (file: string): boolean =>
  file.endsWith(".rs")
  && /(?:^|\/)(?:tests\/|tests\.rs$|cases\.rs$|test_[^/]+\.rs$|[^/]+_tests\.rs$)/.test(file);

export const isTestFile = (file: string): boolean =>
  isJsTestFile(file) || isRustTestFile(file);

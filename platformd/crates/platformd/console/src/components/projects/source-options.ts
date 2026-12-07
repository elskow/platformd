export interface RepoOption {
  full_name: string;
  default_branch?: string;
  private?: boolean;
}

export interface InstallationOption {
  id: number;
  account: string;
}

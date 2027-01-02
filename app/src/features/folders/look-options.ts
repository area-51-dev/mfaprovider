import {
  Briefcase,
  Cloud,
  Code,
  Cross,
  Folder,
  Gamepad2,
  Globe,
  Heart,
  House,
  Landmark,
  Mail,
  Pill,
  Server,
  Shield,
  ShoppingCart,
  Star,
  Users,
  type LucideIcon,
} from "lucide-react";

/** The icons a folder can have. Names are stored in the vault, so they must not change. */
export const FOLDER_ICONS: Record<string, LucideIcon> = {
  folder: Folder,
  briefcase: Briefcase,
  home: House,
  bank: Landmark,
  mail: Mail,
  shopping: ShoppingCart,
  games: Gamepad2,
  people: Users,
  code: Code,
  cloud: Cloud,
  shield: Shield,
  heart: Heart,
  star: Star,
  redcross: Cross,
  medicine: Pill,
  web: Globe,
  server: Server,
};

/** The colours a folder can have; the first is the default. Names are stored in the vault. */
export const FOLDER_COLORS = [
  "blue",
  "gray",
  "red",
  "orange",
  "amber",
  "green",
  "teal",
  "purple",
  "pink",
] as const;

export const DEFAULT_ICON = "folder";
export const DEFAULT_COLOR = "blue";

/** Whole class names, because the styling tool only keeps names it can read in the source. */
export const SWATCH: Record<string, string> = {
  blue: "bg-blue-500",
  gray: "bg-gray-500",
  red: "bg-red-500",
  orange: "bg-orange-500",
  amber: "bg-amber-500",
  green: "bg-green-500",
  teal: "bg-teal-500",
  purple: "bg-purple-500",
  pink: "bg-pink-500",
};

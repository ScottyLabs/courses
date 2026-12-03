// Design preview data. Replace this adapter when the search backend is connected.
export interface SearchFilters {
  department: string;
  offeredIn: string;
  level: string;
  minUnits: string;
  maxUnits: string;
  minFce: string;
  maxFce: string;
  gened: string;
}

export interface PreviewCourse {
  id: string;
  code: string;
  name: string;
  department: string;
  units: number;
  prerequisites: string;
  hoursPerWeek: number | null;
  overallCourse: number | null;
  instructors: string[];
  locations: string[];
  corequisites: string[];
  description: string;
  offeredTerms: string[];
}

export const filterChoices = {
  departments: [
    "Dietrich",
    "Computer Science",
    "Mathematical Sciences",
    "Electrical and Computer Engineering",
  ],
  geneds: [
    { id: "SCS:Department", name: "SCS:Department" },
    { id: "Dietrich:Disciplinary Perspectives", name: "Dietrich:Disciplinary Perspectives" },
    { id: "MCS:Math/Stats/CS", name: "MCS:Math/Stats/CS" },
  ],
};

const designCourse = {
  code: "15-251",
  name: "Great Ideas in Theoretical Computer Science",
  department: "Computer Science",
  units: 12,
  prerequisites: "",
  hoursPerWeek: null,
  overallCourse: null,
  instructors: [],
  locations: [],
  corequisites: [],
  description:
    "This course is about how to use theoretical ideas to formulate and solve problems in computer science. It integrates mathematical material with general problem solving techniques and computer science applications. Examples are drawn from algorithms, complexity theory, game theory, probability theory, graph theory, automata theory, algebra, cryptography, and combinatorics. Assignments involve both mathematical proofs and programming. NOTE: students must achieve a C or better in order to use this course to satisfy the pre-requisite for any subsequent Computer Science course.",
  offeredTerms: ["F 2025", "M2 2025", "S 2025", "F 2024"],
};

// The Figma frame repeats the same course; preserve that content for visual review.
export const previewCourses: PreviewCourse[] = Array.from({ length: 6 }, (_, index) => ({
  ...designCourse,
  id: `design-course-${index}`,
}));

export const emptyFilters = (): SearchFilters => ({
  department: "",
  offeredIn: "",
  level: "",
  minUnits: "",
  maxUnits: "",
  minFce: "",
  maxFce: "",
  gened: "",
});

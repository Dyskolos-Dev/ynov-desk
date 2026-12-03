import type { Grade } from '#lib/api/types.js';

import { formatNumber } from './format.js';

/** Note ramenée sur 20, ou `null` si elle n'est pas numérique. */
export function gradeOn20(grade: Grade): number | null {
	if (grade.value !== null && grade.max !== null) {
		const min = grade.min ?? 0;
		if (grade.max > min) return ((grade.value - min) / (grade.max - min)) * 20;
	}
	if (grade.percentage !== null) return grade.percentage / 5;
	return null;
}

/** Moyenne pondérée par les coefficients (1 par défaut) des notes numériques, sur 20. */
export function averageOn20(grades: Grade[]): number | null {
	let sum = 0;
	let weights = 0;
	for (const grade of grades) {
		const value = gradeOn20(grade);
		if (value === null) continue;
		const weight = grade.coefficient ?? 1;
		if (weight <= 0) continue;
		sum += value * weight;
		weights += weight;
	}
	return weights > 0 ? sum / weights : null;
}

/** Moyenne simple d'une liste de moyennes (les `null` sont ignorés). */
export function meanOf(values: (number | null)[]): number | null {
	const numbers = values.filter((value): value is number => value !== null);
	return numbers.length ? numbers.reduce((a, b) => a + b, 0) / numbers.length : null;
}

/** Note telle que la plateforme l'affiche, sinon « 14,5 / 20 ». */
export function displayGrade(grade: Grade): string {
	if (grade.displayValue) return grade.displayValue;
	if (grade.value !== null) {
		return grade.max !== null
			? `${formatNumber(grade.value)} / ${formatNumber(grade.max)}`
			: formatNumber(grade.value);
	}
	if (grade.percentage !== null) return `${formatNumber(grade.percentage)} %`;
	return '—';
}

/** Couleur sémantique d'une note sur 20. */
export function gradeTone(on20: number | null): 'success' | 'warning' | 'danger' | 'neutral' {
	if (on20 === null) return 'neutral';
	if (on20 >= 12) return 'success';
	if (on20 >= 10) return 'warning';
	return 'danger';
}

export interface GradeGroup {
	name: string;
	grades: Grade[];
	average: number | null;
}

/** Regroupe des notes par clé, dans l'ordre de première apparition. */
export function groupGrades(grades: Grade[], keyOf: (grade: Grade) => string): GradeGroup[] {
	const map = new Map<string, Grade[]>();
	for (const grade of grades) {
		const key = keyOf(grade);
		const list = map.get(key);
		if (list) list.push(grade);
		else map.set(key, [grade]);
	}
	return [...map].map(([name, list]) => ({ name, grades: list, average: averageOn20(list) }));
}

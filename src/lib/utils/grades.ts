import type {
	Course,
	Grade,
	HyperplanningGrade,
	HyperplanningReport,
	IsoDate
} from '#lib/api/types.js';

import { formatNumber, parseDate } from './format.js';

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

// ---------------------------------------------------------------------------
// Notes Hyperplanning
// ---------------------------------------------------------------------------

/** Barème par défaut d'Hyperplanning. */
const DEFAULT_OUT_OF = 20;

/** Date `AAAA-MM-JJ` d'Hyperplanning, à minuit heure locale. */
export function parseIsoDate(date: IsoDate | null): Date | null {
	const match = date ? /^(\d{4})-(\d{2})-(\d{2})$/.exec(date) : null;
	if (!match) return null;
	const parsed = new Date(Number(match[1]), Number(match[2]) - 1, Number(match[3]));
	return Number.isNaN(parsed.getTime()) ? null : parsed;
}

/** Note Hyperplanning ramenée sur 20, ou `null` pour une mention (« Abs »…). */
export function hyperplanningOn20(grade: HyperplanningGrade): number | null {
	if (grade.value === null) return null;
	const outOf = grade.outOf ?? DEFAULT_OUT_OF;
	return outOf > 0 ? (grade.value / outOf) * 20 : null;
}

/** Valeur ramenée sur 20 d'une moyenne sur `outOf` (20 par défaut). */
export function scaleOn20(value: number | null, outOf: number | null): number | null {
	if (value === null) return null;
	const scale = outOf ?? DEFAULT_OUT_OF;
	return scale > 0 ? (value / scale) * 20 : null;
}

/** Barème à afficher après la note (« / 20 ») : seulement pour une note chiffrée. */
export function hyperplanningScale(grade: HyperplanningGrade): string | null {
	if (grade.kind !== 'grade' || grade.value === null) return null;
	return `/ ${formatNumber(grade.outOf ?? DEFAULT_OUT_OF)}`;
}

/**
 * Moyenne pondérée sur 20 des notes qui comptent (chiffrées, ou mentions comptées 0), hors notes
 * bonus et facultatives : estimation quand Hyperplanning ne donne pas la moyenne.
 */
export function hyperplanningAverage(grades: HyperplanningGrade[]): number | null {
	let sum = 0;
	let weights = 0;
	for (const grade of grades) {
		if (grade.isBonus || grade.isOptional) continue;
		const value = hyperplanningOn20(grade);
		if (value === null) continue;
		const weight = grade.coefficient ?? 1;
		if (weight <= 0) continue;
		sum += value * weight;
		weights += weight;
	}
	return weights > 0 ? sum / weights : null;
}

export interface HyperplanningGroup {
	name: string;
	color: string | null;
	grades: HyperplanningGrade[];
	/** Moyenne sur 20 : celle d'Hyperplanning, sinon calculée (`estimated`). */
	average: number | null;
	estimated: boolean;
	classAverage: number | null;
}

/**
 * Notes regroupées par matière, dans l'ordre des matières d'Hyperplanning (puis par ordre
 * d'apparition), avec la moyenne d'Hyperplanning ou, à défaut, une moyenne calculée.
 */
export function groupBySubject(report: HyperplanningReport): HyperplanningGroup[] {
	const groups = new Map<string, HyperplanningGroup>();
	for (const subject of report.subjects) {
		groups.set(subject.name, {
			name: subject.name,
			color: subject.color,
			grades: [],
			average: scaleOn20(subject.average, subject.outOf),
			estimated: false,
			classAverage: scaleOn20(subject.classAverage, subject.outOf)
		});
	}
	for (const grade of report.grades) {
		let group = groups.get(grade.subject);
		if (!group) {
			group = {
				name: grade.subject,
				color: null,
				grades: [],
				average: null,
				estimated: false,
				classAverage: null
			};
			groups.set(grade.subject, group);
		}
		group.grades.push(grade);
	}
	const known = new Set(report.subjects.map((subject) => subject.name));
	return [...groups.values()]
		.filter((group) => group.grades.length > 0 || group.average !== null)
		.map((group) => {
			if (group.average !== null || known.has(group.name)) return group;
			const average = hyperplanningAverage(group.grades);
			return { ...group, average, estimated: average !== null };
		});
}

// ---------------------------------------------------------------------------
// Dernières notes (accueil)
// ---------------------------------------------------------------------------

/** Note de la carte « Dernières notes », quelle que soit sa source. */
export interface LatestGradeItem {
	id: string;
	/** Note affichée : « 15,50 / 20 », « Abs ». */
	value: string;
	on20: number | null;
	title: string;
	subject: string;
	date: Date | null;
}

/** Les `limit` notes Hyperplanning les plus récentes (le relevé est déjà trié). */
export function latestHyperplanning(report: HyperplanningReport, limit: number): LatestGradeItem[] {
	return report.grades.slice(0, limit).map((grade) => {
		const scale = hyperplanningScale(grade);
		return {
			id: grade.id,
			value: scale ? `${grade.displayValue} ${scale}` : grade.displayValue,
			on20: hyperplanningOn20(grade),
			title: grade.description ?? grade.subject,
			subject: grade.subject,
			date: parseIsoDate(grade.date)
		};
	});
}

/** Notes Moodle déjà choisies (les plus récentes), au format de la carte. */
export function latestMoodle(grades: Grade[]): LatestGradeItem[] {
	return grades.map((grade) => ({
		id: grade.id,
		value: displayGrade(grade),
		on20: gradeOn20(grade),
		title: grade.itemName,
		subject: grade.courseName,
		date: grade.gradedAt ? new Date(grade.gradedAt) : null
	}));
}

// ---------------------------------------------------------------------------
// Année scolaire (notes Moodle)
// ---------------------------------------------------------------------------

/**
 * Début de l'année scolaire en cours le `now` : le 1er septembre à minuit (heure locale) de
 * l'année, ou de l'année précédente avant septembre (31 août 2026 → 1er sept. 2025 ;
 * 1er sept. 2026 → 1er sept. 2026 ; janvier 2027 → 1er sept. 2026).
 */
export function schoolYearStart(now: Date): Date {
	const year = now.getMonth() >= 8 ? now.getFullYear() : now.getFullYear() - 1;
	return new Date(year, 8, 1);
}

/** Notes Moodle de l'année scolaire en cours, et le nombre de notes sans date écartées. */
export interface SchoolYearGrades {
	grades: Grade[];
	/** Notes sans date dont le cours n'est pas de cette année (ou de date inconnue). */
	hiddenUndated: number;
}

/**
 * Ne garde que les notes Moodle de l'année scolaire en cours (depuis le 1er septembre, voir
 * {@link schoolYearStart}). Une note datée compte selon sa date. Une note sans date (total du
 * cours, note posée sans date de correction) compte selon son cours : gardée si le cours commence
 * cette année scolaire, écartée sinon, ou si le cours ou sa date de début sont inconnus.
 */
export function currentSchoolYearGrades(
	grades: Grade[],
	courses: Pick<Course, 'id' | 'startDate'>[],
	now: Date
): SchoolYearGrades {
	const start = schoolYearStart(now).getTime();
	const courseStart = new Map<number, number | null>();
	for (const course of courses) {
		courseStart.set(course.id, parseDate(course.startDate)?.getTime() ?? null);
	}
	const kept: Grade[] = [];
	let hiddenUndated = 0;
	for (const grade of grades) {
		const at = parseDate(grade.gradedAt)?.getTime();
		if (at !== undefined) {
			if (at >= start) kept.push(grade);
			continue;
		}
		const begins = grade.courseId === null ? null : (courseStart.get(grade.courseId) ?? null);
		if (begins !== null && begins >= start) kept.push(grade);
		else hiddenUndated += 1;
	}
	return { grades: kept, hiddenUndated };
}

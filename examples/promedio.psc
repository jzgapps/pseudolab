Algoritmo Promedio
	Definir n, i Como Entero;
	Definir suma, x Como Real;
	Escribir "Cantidad de datos:";
	Leer n;
	suma <- 0;
	Para i <- 1 Hasta n Hacer
		Escribir "Dato ", i, ":";
		Leer x;
		suma <- suma + x;
	FinPara
	Escribir "El promedio es: ", suma/n;
FinAlgoritmo

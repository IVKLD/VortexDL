import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { FieldTree, form } from '@angular/forms/signals';
import { soundCloudUrl } from '@shared/validators/form.validators';
import { FieldTesterState } from './field-tester.state';

class TestFieldTester extends FieldTesterState {
    public canTestField(field: FieldTree<string>): boolean {
        return this.canTest(field);
    }
}

describe('FieldTesterState', () => {
    it('only allows testing non-empty valid values', () => {
        const field = TestBed.runInInjectionContext(() =>
            form(signal(''), f => soundCloudUrl(f)),
        );
        const tester = new TestFieldTester();

        expect(tester.canTestField(field)).toBe(false);

        field().value.set('https://example.com/artist');
        field().markAsDirty();
        expect(tester.canTestField(field)).toBe(false);

        field().value.set('https://soundcloud.com/artist');
        expect(tester.canTestField(field)).toBe(true);

        field().value.set('   ');
        expect(tester.canTestField(field)).toBe(false);
    });
});
